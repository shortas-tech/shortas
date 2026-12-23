import React, { useState, useEffect, useRef, useId } from 'react';
import { ChevronRight, Shuffle, X } from 'lucide-react';
import { RouteDto, RoutingPolicy, DomainDto, ConditionRouteDto, ConditionalRouting, apiService } from '../services/api';
import { ConditionsEditor, ConditionsEditorHandle } from './ConditionsEditor';
import Dropdown from './Dropdown';
import { useWorkspace } from '../contexts/WorkspaceContext';
import { destinationError } from '../utils/destination';
import {
  linkPreviewErrors,
  previewDescriptionError,
  previewImageUrlError,
  previewTitleError,
} from '../utils/linkPreview';
import { isMenuOpen } from '../utils/openMenu';
import './DesignSystem.css';
import './RouteForm.css';

interface RouteFormProps {
  route?: RouteDto | null;
  domains: DomainDto[];
  workspaces?: any[];
  onSave: (data: Partial<RouteDto>) => Promise<void>;
  onCancel: () => void;
  showWorkspace?: boolean;
}

// Fields managed by the API — never sent on create/update
const API_MANAGED_FIELDS = ['id', 'status', 'terminal', 'ttl', 'domain'] as const;

const stripApiManagedFields = (data: Partial<RouteDto>): Partial<RouteDto> => {
  const cleaned = { ...data };
  for (const key of API_MANAGED_FIELDS) {
    delete (cleaned as any)[key];
  }
  if (cleaned.properties) {
    const { routeId, ownerId, creatorId, ...restProps } = cleaned.properties;
    cleaned.properties = restProps as any;
  }
  return cleaned;
};

const cleanCondition = (condition: any): any => {
  if (!condition || typeof condition !== 'object') return condition;

  const cleaned: any = {};
  for (const [key, value] of Object.entries(condition)) {
    if (value === null || value === undefined) continue;

    if (typeof value === 'object' && !Array.isArray(value)) {
      const cleanedNested: any = {};
      for (const [nestedKey, nestedValue] of Object.entries(value as object)) {
        if (nestedValue === null || nestedValue === undefined || nestedValue === '') continue;
        if (Array.isArray(nestedValue) && nestedValue.length === 0) continue;
        cleanedNested[nestedKey] = nestedValue;
      }
      if (Object.keys(cleanedNested).length > 0) {
        cleaned[key] = cleanedNested;
      }
    } else if (Array.isArray(value)) {
      if (value.length > 0) {
        cleaned[key] = value.map((item) =>
          typeof item === 'object' ? cleanCondition(item) : item
        );
      }
    } else {
      cleaned[key] = value;
    }
  }
  return cleaned;
};

const cleanPolicy = (policy: any): any => {
  if (!policy || policy === 'Basic' || policy === 'Mirroring') return policy;
  if (typeof policy === 'object' && policy.type === 'Conditional') {
    return {
      type: 'Conditional',
      conditions: (policy.conditions || []).map((cond: any) => ({
        key: cond.key,
        condition: cleanCondition(cond.condition),
      })),
    };
  }
  return policy;
};

// Parse existing conditional policy into conditions array.
// Destinations are stored inline in the policy (single-route model).
const parseConditionsFromPolicy = (policy?: RoutingPolicy): ConditionRouteDto[] => {
  if (!policy || typeof policy !== 'object' || policy.type !== 'Conditional') {
    return [];
  }
  return (policy.conditions || []).map((routing: ConditionalRouting) => ({
    dest: routing.dest || '',
    condition: routing.condition,
  }));
};

const HTTP_CODES = [301, 302, 307, 308];

const HTTP_CODE_DESCRIPTIONS: Record<number, string> = {
  301: 'Permanent redirect - browsers cache this',
  302: 'Temporary redirect - default, no caching',
  307: 'Temporary, preserves request method',
  308: 'Permanent, preserves request method',
};

type SectionKey = 'redirect' | 'conditions' | 'options';

/** A section that opens and closes, showing its current value in the heading. */
const FormSection: React.FC<{
  title: string;
  value: string;
  open: boolean;
  onToggle: (open: boolean) => void;
  children: React.ReactNode;
}> = ({ title, value, open, onToggle, children }) => (
  <details className="rf-section" open={open} onToggle={(e) => onToggle(e.currentTarget.open)}>
    <summary>
      <span className="ledger-title">{title}</span>
      <span className="rf-section-value">{value}</span>
      <ChevronRight size={16} className="rf-chevron" aria-hidden="true" />
    </summary>
    <div className="rf-section-body">{children}</div>
  </details>
);

const conditionsSummary = (count: number) =>
  count === 0 ? 'None' : `${count} condition${count === 1 ? '' : 's'}`;

const optionsSummary = (properties?: Partial<NonNullable<RouteDto['properties']>>): string =>
  [
    properties?.tags?.length ? properties.tags.join(', ') : '',
    properties?.opengraph ? 'OpenGraph' : '',
    properties?.allowDebug ? 'Debug' : '',
    properties?.conversionOptOut ? 'No conversion tracking' : '',
  ]
    .filter(Boolean)
    .join(' · ') || 'Default';

const RouteForm: React.FC<RouteFormProps> = ({
  route,
  domains,
  workspaces,
  onSave,
  onCancel,
  showWorkspace,
}) => {
  const isEdit = !!route;
  const optId = useId();
  const { currentWorkspaceId } = useWorkspace();

  // Only allow creating routes on verified domains
  // For edit mode, include the current domain even if it became unverified
  const verifiedDomains = domains.filter((d) => d.verificationStatus === 'Verified');
  const availableDomains = isEdit ? domains : verifiedDomains;

  const buildInitialData = (): Partial<RouteDto> => {
    if (route) {
      // For edit mode, use conditions from route if available, otherwise parse from policy
      const conditions = route.conditions?.length
        ? route.conditions
        : parseConditionsFromPolicy(route.policy);
      return {
        ...route,
        policy: cleanPolicy(route.policy) || 'Basic',
        domainId: route.domainId || route.properties?.domainId || '',
        conditions,
      };
    }
    return {
      switch: 'main',
      link: '',
      dest: '',
      destFormat: 'Http',
      code: 302,
      policy: 'Basic',
      domainId: '',
      conditions: [],
      properties: {
        routeId: '',
        domainId: '',
        ownerId: '',
        scripts: [],
        tags: [],
        custom: {},
        opengraph: false,
        allowDebug: false,
      },
    };
  };

  const [formData, setFormData] = useState<Partial<RouteDto>>(buildInitialData);
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [touched, setTouched] = useState<Record<string, boolean>>({});
  const [generatingLink, setGeneratingLink] = useState(false);
  const formRef = useRef<HTMLFormElement>(null);
  // Sections that hold something open at first. Options also open to show
  // why a route without a workspace cannot drive conversions.
  const initialSections = (data: Partial<RouteDto>): Record<SectionKey, boolean> => ({
    redirect: isEdit && !!data.code && data.code !== 302,
    conditions: (data.conditions?.length ?? 0) > 0,
    options: isEdit && (optionsSummary(data.properties) !== 'Default' || !data.properties?.workspaceId),
  });
  const [openSections, setOpenSections] = useState(() => initialSections(formData));
  const toggleSection = (key: SectionKey) => (open: boolean) =>
    setOpenSections((sections) => (sections[key] === open ? sections : { ...sections, [key]: open }));
  // Bumped when a submit finds errors, to bring the first one into view.
  const [rejected, setRejected] = useState(0);
  useEffect(() => {
    if (rejected) formRef.current?.querySelector<HTMLElement>('.invalid, .app-select-error')?.focus();
  }, [rejected]);
  const conditionsRef = useRef<ConditionsEditorHandle>(null);

  // Re-initialize when route prop changes
  useEffect(() => {
    const data = buildInitialData();
    setFormData(data);
    setOpenSections(initialSections(data));
    setErrors({});
    setTouched({});
    setSaveError(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [route]);

  // Auto-select domain when there is exactly one available and creating a new route
  const singleDomain = !isEdit && verifiedDomains.length === 1;
  useEffect(() => {
    if (singleDomain && !formData.domainId) {
      const domainId = verifiedDomains[0].id;
      setFormData((prev) => ({ ...prev, domainId }));
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [verifiedDomains, singleDomain]);

  // Default the workspace when creating a new route: prefer whichever
  // workspace is currently selected app-wide, falling back to the only
  // workspace available if there's just one.
  const singleWorkspace = !isEdit && (workspaces || []).length === 1;
  useEffect(() => {
    if (isEdit || formData.properties?.workspaceId) return;
    if (currentWorkspaceId && (workspaces || []).some((ws: any) => ws.id === currentWorkspaceId)) {
      setFormData((prev) => ({
        ...prev,
        properties: { ...prev.properties, workspaceId: currentWorkspaceId } as any,
      }));
    } else if (singleWorkspace) {
      const wsId = workspaces![0].id;
      setFormData((prev) => ({
        ...prev,
        properties: { ...prev.properties, workspaceId: wsId } as any,
      }));
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [workspaces, singleWorkspace, currentWorkspaceId]);

  // Escape key handler
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !isMenuOpen()) {
        onCancel();
      }
    };
    document.addEventListener('keydown', handleKeyDown);
    return () => document.removeEventListener('keydown', handleKeyDown);
  }, [onCancel]);

  const handleChange = (field: keyof RouteDto, value: any) => {
    setFormData((prev) => ({ ...prev, [field]: value }));
    // Clear error when user types
    if (errors[field]) {
      setErrors((prev) => {
        const next = { ...prev };
        delete next[field];
        return next;
      });
    }
  };

  const handlePropertyChange = (key: string, value: any) => {
    setFormData((prev) => ({
      ...prev,
      properties: { ...prev.properties, [key]: value } as any,
    }));
    if (errors[key]) {
      setErrors((prev) => {
        const next = { ...prev };
        delete next[key];
        return next;
      });
    }
  };

  const handleBlur = (field: string) => {
    setTouched((prev) => ({ ...prev, [field]: true }));
    validateField(field);
  };

  const validateField = (field: string): string | null => {
    let error: string | null = null;
    switch (field) {
      case 'domainId':
        if (!formData.domainId?.trim()) error = 'Domain is required';
        break;
      case 'link':
        if (!formData.link?.trim()) error = 'Short link is required';
        break;
      case 'dest':
        error = destinationError(formData.dest) ?? null;
        break;
      case 'ogTitle':
        if (formData.properties?.opengraph) error = previewTitleError(formData.properties) ?? null;
        break;
      case 'ogDescription':
        if (formData.properties?.opengraph) error = previewDescriptionError(formData.properties) ?? null;
        break;
      case 'ogImageUrl':
        if (formData.properties?.opengraph) error = previewImageUrlError(formData.properties) ?? null;
        break;
    }
    setErrors((prev) => {
      const next = { ...prev };
      if (error) next[field] = error;
      else delete next[field];
      return next;
    });
    return error;
  };

  const handleGenerateLink = async () => {
    const domainId = formData.domainId?.trim();
    if (!domainId) {
      setErrors((prev) => ({ ...prev, domainId: 'Select a domain first to generate a link' }));
      setTouched((prev) => ({ ...prev, domainId: true }));
      return;
    }
    setGeneratingLink(true);
    try {
      const result = await apiService.routes.suggestLink(domainId);
      handleChange('link', result.link);
      // Clear link error if present
      setErrors((prev) => {
        const next = { ...prev };
        delete next.link;
        return next;
      });
    } catch (err: any) {
      const message =
        err?.response?.data?.message || 'Failed to generate link';
      setSaveError(message);
    } finally {
      setGeneratingLink(false);
    }
  };

  const validate = (): boolean => {
    const newErrors: Record<string, string> = {};
    if (!formData.domainId?.trim()) newErrors.domainId = 'Domain is required';
    if (!formData.link?.trim()) newErrors.link = 'Short link is required';
    const destError = destinationError(formData.dest);
    if (destError) newErrors.dest = destError;
    Object.assign(newErrors, linkPreviewErrors(formData.properties ?? {}));
    setErrors(newErrors);
    setTouched({ domainId: true, link: true, dest: true, ogTitle: true, ogDescription: true, ogImageUrl: true });
    // Always call through — it also touches/expands the invalid conditional
    // rules so their errors become visible, not just a short-circuit check.
    const conditionsValid = conditionsRef.current?.validate() ?? true;
    const previewValid = !newErrors.ogTitle && !newErrors.ogDescription && !newErrors.ogImageUrl;
    setOpenSections((sections) => ({
      ...sections,
      conditions: sections.conditions || !conditionsValid,
      options: sections.options || !previewValid,
    }));
    return Object.keys(newErrors).length === 0 && conditionsValid;
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!validate()) {
      setRejected((n) => n + 1);
      return;
    }

    setSaving(true);
    setSaveError(null);

    try {
      const dataToSave: Partial<RouteDto> = {
        ...formData,
        switch: 'main',  // Always set switch to 'main' - child routes are managed by API
        properties: formData.properties
          ? { ...formData.properties, domainId: formData.domainId! }
          : {
              routeId: '',
              domainId: formData.domainId!,
              ownerId: '',
              scripts: [],
              tags: [],
              custom: {},
              opengraph: false,
              allowDebug: false,
            },
      };

      // Remove policy field - it's auto-determined based on conditions
      delete (dataToSave as any).policy;

      const cleaned = stripApiManagedFields(dataToSave);
      // Link and domain are immutable after creation — don't send them on update
      if (isEdit) {
        delete (cleaned as any).link;
        delete (cleaned as any).domainId;
      }
      await onSave(cleaned);
    } catch (err: any) {
      const message =
        err?.response?.data?.message ||
        err?.message ||
        'Failed to save route. Please try again.';
      setSaveError(message);
    } finally {
      setSaving(false);
    }
  };

  const invalid = (field: string) => !!(touched[field] && errors[field]);
  /** What ties an input to its label (`<optId>-<field>`), its error and its style. */
  const inputProps = (field: string) => ({
    id: `${optId}-${field}`,
    className: `form-control${invalid(field) ? ' invalid' : ''}`,
    'aria-invalid': invalid(field) || undefined,
    'aria-describedby': `${optId}-${field}-note`,
    onBlur: () => handleBlur(field),
    disabled: saving,
  });
  /** The field's error, or its hint while it has none. */
  const note = (field: string, hint?: React.ReactNode) =>
    invalid(field) ? (
      <p className="field-error" id={`${optId}-${field}-note`}>{errors[field]}</p>
    ) : hint ? (
      <p className="field-hint" id={`${optId}-${field}-note`}>{hint}</p>
    ) : null;
  const label = (field: string, text: string, required = false) => (
    <label className="field-label" htmlFor={`${optId}-${field}`}>
      {text}
      {required && <span className="field-required" aria-hidden="true"> *</span>}
    </label>
  );

  const domainName = availableDomains.find((d) => d.id === formData.domainId)?.name ?? route?.domain?.name;
  const workspaceName = (workspaces || []).find((ws: any) => ws.id === formData.properties?.workspaceId)?.name;
  const link = (formData.link ?? '').replace(/^\//, '');
  const properties = formData.properties;

  return (
    <form ref={formRef} className="rf-form" onSubmit={handleSubmit} noValidate>
      <div className="page-title-section">
        <h1 className="page-title">{isEdit ? 'Edit Route' : 'Create New Route'}</h1>
        <p className="page-subtitle">
          {isEdit ? 'Update your short link settings' : 'Set up a new short link with custom destination'}
        </p>
      </div>

      {saveError && (
        <div className="alert alert-error rf-save-error" role="alert">
          <span>{saveError}</span>
          <button type="button" className="row-btn" aria-label="Dismiss" onClick={() => setSaveError(null)}>
            <X size={16} aria-hidden="true" />
          </button>
        </div>
      )}

      <section className="ledger-section rf-setup">
        <div className="ledger-head">
          <h2 className="ledger-title">Link Setup</h2>
        </div>
        <div className="rf-section-body">
          {isEdit ? (
            <>
              <dl className="facts">
                {showWorkspace && (
                  <div>
                    <dt>Workspace</dt>
                    <dd>{workspaceName ?? 'None'}</dd>
                  </div>
                )}
                <div>
                  <dt>Domain</dt>
                  <dd className="address">{domainName ?? 'None'}</dd>
                </div>
                <div>
                  <dt>Short link</dt>
                  <dd className="address">{link}</dd>
                </div>
              </dl>
              <p className="field-hint">These cannot be changed after creation.</p>
            </>
          ) : (
            <>
              {showWorkspace && (
                <div className="field">
                  <span className="field-label">Workspace</span>
                  <Dropdown
                    block
                    label="Workspace"
                    value={properties?.workspaceId || ''}
                    onChange={(v) => handlePropertyChange('workspaceId', v)}
                    disabled={saving || singleWorkspace}
                    placeholder="Select a workspace..."
                    options={(workspaces || []).map((ws: any) => ({ value: ws.id, label: ws.name }))}
                  />
                  <p className="field-hint">Workspace cannot be changed later</p>
                </div>
              )}

              <div className="field">
                <span className="field-label">
                  Domain<span className="field-required" aria-hidden="true"> *</span>
                </span>
                <Dropdown
                  block
                  label="Domain"
                  value={formData.domainId || ''}
                  onChange={(v) => {
                    handleChange('domainId', v);
                    handlePropertyChange('domainId', v);
                    // Validate against the newly selected value directly rather than
                    // handleBlur(), which would re-read formData.domainId from this
                    // render's stale closure (still empty) and re-add the error.
                    setTouched((prev) => ({ ...prev, domainId: true }));
                    setErrors((prev) => {
                      const next = { ...prev };
                      if (!v?.trim()) next.domainId = 'Domain is required';
                      else delete next.domainId;
                      return next;
                    });
                  }}
                  disabled={saving || singleDomain}
                  error={invalid('domainId')}
                  placeholder="Select a domain..."
                  options={availableDomains.map((d) => ({ value: d.id, label: `${d.name}${d.isShared ? ' (Shared)' : ''}` }))}
                />
                {note('domainId', 'Only verified domains are available')}
              </div>

              <div className="field">
                {label('link', 'Short Link', true)}
                <div className="rf-input-with-action">
                  <input
                    {...inputProps('link')}
                    type="text"
                    placeholder="my-link"
                    autoCapitalize="none"
                    value={formData.link || ''}
                    onChange={(e) => handleChange('link', e.target.value)}
                  />
                  <button
                    type="button"
                    className="btn btn-outline"
                    onClick={handleGenerateLink}
                    disabled={saving || generatingLink}
                    title="Generate a random short link"
                  >
                    <Shuffle size={14} aria-hidden="true" />
                    {generatingLink ? 'Generating...' : 'Generate'}
                  </button>
                </div>
                {note('link', 'The path after the domain (e.g. promo, launch-2025) or click Generate')}
              </div>

              <p className="rf-address" data-testid="short-address">
                <span>Short address</span>
                <strong className="address">
                  {domainName ? `${domainName}/${link || '…'}` : 'Select a domain first'}
                </strong>
              </p>
            </>
          )}

          <div className="field">
            {label('dest', 'Destination URL', true)}
            <input
              {...inputProps('dest')}
              type="text"
              inputMode="url"
              placeholder="https://example.com/destination"
              value={formData.dest || ''}
              onChange={(e) => handleChange('dest', e.target.value)}
            />
            {note('dest')}
          </div>
        </div>
      </section>

      <FormSection
        title="Redirect Options"
        value={String(formData.code ?? 302)}
        open={openSections.redirect}
        onToggle={toggleSection('redirect')}
      >
        <div className="field">
          <span className="field-label" id={`${optId}-code`}>HTTP Code</span>
          <div className="option-group" role="group" aria-labelledby={`${optId}-code`}>
            {HTTP_CODES.map((code) => (
              <button
                key={code}
                type="button"
                className={`option-btn${(formData.code ?? 302) === code ? ' active' : ''}`}
                aria-pressed={(formData.code ?? 302) === code}
                onClick={() => handleChange('code', code)}
                disabled={saving}
              >
                {code}
              </button>
            ))}
          </div>
          <p className="field-hint">{HTTP_CODE_DESCRIPTIONS[formData.code ?? 302]}</p>
        </div>
      </FormSection>

      <FormSection
        title="Conditional Routes"
        value={conditionsSummary(formData.conditions?.length ?? 0)}
        open={openSections.conditions}
        onToggle={toggleSection('conditions')}
      >
        <ConditionsEditor
          ref={conditionsRef}
          conditions={formData.conditions || []}
          onChange={(conditions) => handleChange('conditions' as any, conditions)}
        />
      </FormSection>

      <FormSection
        title="Tags & Options"
        value={optionsSummary(properties)}
        open={openSections.options}
        onToggle={toggleSection('options')}
      >
        <div className="field">
          {label('tags', 'Tags (comma-separated)')}
          <input
            id={`${optId}-tags`}
            className="form-control"
            type="text"
            placeholder="marketing, campaign, promo"
            value={properties?.tags?.join(', ') || ''}
            onChange={(e) =>
              handlePropertyChange('tags', e.target.value.split(',').map((s) => s.trim()).filter(Boolean))
            }
            disabled={saving}
          />
        </div>

        <div className="rf-switches">
          <label className="switch-row">
            <span className="switch-row-text" id={`${optId}-opengraph`}>Enable OpenGraph</span>
            <input
              type="checkbox"
              role="switch"
              className="switch"
              aria-labelledby={`${optId}-opengraph`}
              checked={formData.properties?.opengraph || false}
              onChange={(e) => handlePropertyChange('opengraph', e.target.checked)}
              disabled={saving}
            />
          </label>

          {/* Hidden, not cleared, while off: turning it back on restores them. */}
          {properties?.opengraph && (
            <div className="rf-preview-fields">
              <p className="field-hint">
                Shown when the link is shared in apps such as Slack, WhatsApp or X. People who open it still go
                to the destination. Apps keep a preview for a while, so changes can take time to appear there.
              </p>
              <div className="field">
                {label('ogTitle', 'Preview title', true)}
                <input
                  {...inputProps('ogTitle')}
                  type="text"
                  placeholder="Spring sale: everything 20% off"
                  value={properties.ogTitle || ''}
                  onChange={(e) => handlePropertyChange('ogTitle', e.target.value)}
                />
                {note('ogTitle')}
              </div>
              <div className="field">
                {label('ogDescription', 'Preview description')}
                <textarea
                  {...inputProps('ogDescription')}
                  rows={2}
                  value={properties.ogDescription || ''}
                  onChange={(e) => handlePropertyChange('ogDescription', e.target.value)}
                />
                {note('ogDescription')}
              </div>
              <div className="field">
                {label('ogImageUrl', 'Preview image URL')}
                <input
                  {...inputProps('ogImageUrl')}
                  type="url"
                  inputMode="url"
                  placeholder="https://example.com/card.png"
                  value={properties.ogImageUrl || ''}
                  onChange={(e) => handlePropertyChange('ogImageUrl', e.target.value)}
                />
                {note('ogImageUrl', 'An https address. 1200 x 630 pixels suits most apps.')}
              </div>
            </div>
          )}

          <label className="switch-row">
            <span className="switch-row-text" id={`${optId}-debug`}>Allow Debug</span>
            <input
              type="checkbox"
              role="switch"
              className="switch"
              aria-labelledby={`${optId}-debug`}
              checked={formData.properties?.allowDebug || false}
              onChange={(e) => handlePropertyChange('allowDebug', e.target.checked)}
              disabled={saving}
            />
          </label>

          <label className="switch-row">
            <span className="switch-row-text">
              <span id={`${optId}-cv-optout`}>Exclude from conversion tracking</span>
              <small id={`${optId}-cv-optout-help`}>
                {formData.properties?.workspaceId
                  ? 'While a conversion covers this route, shortas_cid is added to its destination. Exclude the route if its destination is signed or rejects unknown parameters.'
                  : 'This route belongs to no workspace, so it cannot drive conversions.'}
              </small>
            </span>
            <input
              type="checkbox"
              role="switch"
              className="switch"
              aria-labelledby={`${optId}-cv-optout`}
              aria-describedby={`${optId}-cv-optout-help`}
              checked={formData.properties?.conversionOptOut || false}
              onChange={(e) => handlePropertyChange('conversionOptOut', e.target.checked)}
              disabled={saving || !formData.properties?.workspaceId}
            />
          </label>
        </div>
      </FormSection>

      <div className="form-actions">
        <button type="button" className="btn btn-outline" onClick={onCancel} disabled={saving}>
          Cancel
        </button>
        <button type="submit" className="btn btn-primary" disabled={saving}>
          {saving ? 'Saving...' : isEdit ? 'Update Route' : 'Create Route'}
        </button>
      </div>
    </form>
  );
};

export default RouteForm;
