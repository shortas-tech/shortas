import React, { useEffect, useState } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import { ArrowDown, ArrowUp, Plus, Trash2 } from 'lucide-react';
import {
  apiService,
  ConversionDomainDto,
  ConversionDto,
  ConversionInputDto,
  ConversionStepDto,
  CountingMode,
} from '../../services/api';
import { useAlert } from '../../contexts/AlertContext';
import Dropdown from '../Dropdown';
import LedgerSection from '../LedgerSection';
import LoadingSpinner from '../LoadingSpinner';
import RoutePicker from './RoutePicker';
import SecretDialog from './SecretDialog';
import { apiErrors, errorMessage, MAX_STEPS, validate } from './validation';
import { ConversionPageProps } from './Conversions';

/** The key of a saved step cannot change. */
interface FormStep extends ConversionStepDto {
  saved?: boolean;
}

interface Form extends Omit<ConversionInputDto, 'allowed_origins' | 'window_days' | 'route_ids' | 'steps'> {
  steps: FormStep[];
  origins: string;
  windowDays: string;
  filtered: boolean;
  routeIds: string[];
}

const EMPTY: Form = {
  name: '',
  currency: 'EUR',
  windowDays: '30',
  counting: 'OncePerClick',
  domain_id: null,
  origins: '',
  server_values_only: false,
  steps: [{ key: '', name: '' }],
  filtered: false,
  routeIds: [],
};

const toForm = (c: ConversionDto): Form => ({
  name: c.name,
  currency: c.currency,
  windowDays: String(c.window_days),
  counting: c.counting,
  domain_id: c.domain_id ?? null,
  origins: c.allowed_origins.join('\n'),
  server_values_only: c.server_values_only,
  steps: c.steps.map((s) => ({ ...s, saved: true })),
  filtered: !!c.route_ids,
  routeIds: c.route_ids ?? [],
});

const toInput = (f: Form): ConversionInputDto => ({
  name: f.name.trim(),
  currency: f.currency.trim().toUpperCase(),
  window_days: Number(f.windowDays),
  counting: f.counting,
  domain_id: f.domain_id,
  allowed_origins: f.origins.split('\n').map((o) => o.trim()).filter(Boolean),
  server_values_only: f.server_values_only,
  steps: f.steps.map((s) => ({
    key: s.key,
    name: s.name.trim(),
    ...(s.default_value ? { default_value: s.default_value } : {}),
  })),
  route_ids: f.filtered ? f.routeIds : null,
});

const ConversionEditor: React.FC<ConversionPageProps> = ({ workspaceId }) => {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const { showToast } = useAlert();
  const [existing, setExisting] = useState<ConversionDto | null>(null);
  const [form, setForm] = useState<Form>(EMPTY);
  const [domains, setDomains] = useState<ConversionDomainDto[]>([]);
  const [domainsFailed, setDomainsFailed] = useState(false);
  const [loading, setLoading] = useState(!!id);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [saving, setSaving] = useState(false);
  const [created, setCreated] = useState<{ id: string; secret: string } | null>(null);

  useEffect(() => {
    let current = true;
    apiService.conversions
      .domains(workspaceId)
      .then((list) => current && setDomains(list))
      .catch(() => current && setDomainsFailed(true));
    if (id) {
      apiService.conversions
        .get(workspaceId, id)
        .then((c) => {
          if (!current) return;
          setExisting(c);
          setForm(toForm(c));
        })
        .catch((err) => current && setLoadError(errorMessage(err, 'Failed to load the conversion.')))
        .finally(() => current && setLoading(false));
    }
    return () => {
      current = false;
    };
  }, [workspaceId, id]);

  const set = (change: Partial<Form>) => setForm((f) => ({ ...f, ...change }));

  const setStep = (index: number, change: Partial<ConversionStepDto>) =>
    set({ steps: form.steps.map((s, i) => (i === index ? { ...s, ...change } : s)) });

  const moveStep = (index: number, by: number) => {
    const steps = [...form.steps];
    [steps[index], steps[index + by]] = [steps[index + by], steps[index]];
    set({ steps });
    setErrors({});
  };

  const removeStep = (index: number) => {
    set({ steps: form.steps.filter((_, i) => i !== index) });
    setErrors({});
  };

  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    const input = toInput(form);
    const found = validate(input);
    setErrors(found);
    if (Object.keys(found).length) return;

    setSaving(true);
    try {
      if (existing) {
        await apiService.conversions.update(workspaceId, existing.id, existing.version, input);
        navigate(`/conversions/${existing.id}`);
      } else {
        const result = await apiService.conversions.create(workspaceId, input);
        setCreated({ id: result.id, secret: result.secret_key });
      }
    } catch (err) {
      setErrors(apiErrors(err));
      showToast(errorMessage(err, 'Failed to save the conversion'), 'error');
    } finally {
      setSaving(false);
    }
  };

  if (loading) return <div className="container"><LoadingSpinner message="Loading conversion..." /></div>;
  if (loadError) return <div className="container"><div className="alert alert-error">{loadError}</div></div>;
  if (existing?.status === 'Archived') {
    return <div className="container"><div className="alert alert-info">An archived conversion cannot be changed.</div></div>;
  }

  const error = (field: string) =>
    errors[field] && <span className="field-error" role="alert">{errors[field]}</span>;
  const inputProps = (field: string) => ({
    className: `form-control${errors[field] ? ' invalid' : ''}`,
    'aria-invalid': !!errors[field] || undefined,
  });
  // A domain that is no longer offered still has to be shown.
  const unknownDomain = form.domain_id && !domains.some((d) => d.id === form.domain_id);

  return (
    <div className="container">
      <div className="page-header">
        <div className="page-title-section">
          <h1 className="page-title">{existing ? 'Edit conversion' : 'New conversion'}</h1>
        </div>
      </div>

      <form className="cv-form" onSubmit={save} noValidate>
        <LedgerSection title="Basics">
          <div className="cv-grid">
            <div className="field">
              <label className="field-label" htmlFor="cv-name">Name</label>
              <input id="cv-name" {...inputProps('name')} value={form.name} onChange={(e) => set({ name: e.target.value })} />
              {error('name')}
            </div>
            <div className="field">
              <span className="field-label">Short domain</span>
              <Dropdown
                block
                label="Short domain"
                value={form.domain_id ?? ''}
                onChange={(v) => set({ domain_id: v || null })}
                error={!!errors.domain_id}
                placeholder="Choose later"
                options={[
                  { value: '', label: 'Choose later' },
                  ...domains.map((d) => ({
                    value: d.id,
                    label: `${d.name}${d.is_shared ? ' (Shared)' : ''}${d.verified ? '' : ' (not verified)'}`,
                  })),
                  ...(unknownDomain ? [{ value: form.domain_id!, label: 'Current domain' }] : []),
                ]}
              />
              {domainsFailed && <span className="field-error">Failed to load domains.</span>}
              {error('domain_id') || (
                <span className="field-hint">Serves the script and receives events. Needed for activation.</span>
              )}
            </div>
            <div className="field">
              <label className="field-label" htmlFor="cv-currency">Currency</label>
              <input id="cv-currency" {...inputProps('currency')} maxLength={3} value={form.currency} onChange={(e) => set({ currency: e.target.value.toUpperCase() })} />
              {error('currency')}
            </div>
            <div className="field">
              <label className="field-label" htmlFor="cv-window">Attribution window (days)</label>
              <input id="cv-window" {...inputProps('window_days')} inputMode="numeric" value={form.windowDays} onChange={(e) => set({ windowDays: e.target.value })} />
              {error('window_days')}
            </div>
            <div className="field">
              <span className="field-label">Counting</span>
              <Dropdown
                block
                label="Counting"
                value={form.counting}
                onChange={(v) => set({ counting: v as CountingMode })}
                options={[
                  { value: 'OncePerClick', label: 'Once per click' },
                  { value: 'Every', label: 'Every conversion' },
                ]}
              />
              <span className="field-hint">
                {form.counting === 'Every'
                  ? 'Every distinct event counts. Good for orders.'
                  : 'Each step counts once per click. Good for signups.'}
              </span>
            </div>
          </div>
        </LedgerSection>

        <LedgerSection title="Steps" summary="In order. The last one is the conversion, and its values are the revenue.">
          {form.steps.map((step, i) => (
            <div className="cv-step" key={i}>
              <span className="cv-step-number">{i + 1}</span>
              <div>
                <input {...inputProps(`steps[${i}].name`)} aria-label={`Step ${i + 1} name`} placeholder="Name" value={step.name} onChange={(e) => setStep(i, { name: e.target.value })} />
                {error(`steps[${i}].name`)}
              </div>
              <div>
                <input {...inputProps(`steps[${i}].key`)} aria-label={`Step ${i + 1} key`} placeholder="key" value={step.key} disabled={step.saved} onChange={(e) => setStep(i, { key: e.target.value })} />
                {error(`steps[${i}].key`)}
              </div>
              <div>
                <input {...inputProps(`steps[${i}].default_value`)} aria-label={`Step ${i + 1} default value`} placeholder="Default value" inputMode="decimal" value={step.default_value ?? ''} onChange={(e) => setStep(i, { default_value: e.target.value.trim() })} />
                {error(`steps[${i}].default_value`)}
              </div>
              <div className="cv-step-buttons">
                <button type="button" className="row-btn" aria-label={`Move step ${i + 1} up`} disabled={i === 0} onClick={() => moveStep(i, -1)}><ArrowUp size={14} /></button>
                <button type="button" className="row-btn" aria-label={`Move step ${i + 1} down`} disabled={i === form.steps.length - 1} onClick={() => moveStep(i, 1)}><ArrowDown size={14} /></button>
                <button type="button" className="row-btn" aria-label={`Remove step ${i + 1}`} disabled={form.steps.length === 1} onClick={() => removeStep(i)}><Trash2 size={14} /></button>
              </div>
            </div>
          ))}
          {error('steps')}
          {!!existing?.archived_steps.length && (
            <p className="field-hint">
              Archived: {existing.archived_steps.map((s) => `${s.name} (${s.key})`).join(', ')}. Add a step with the same key to bring one back.
            </p>
          )}
          {existing && existing.status !== 'Draft' && (
            <p className="field-hint">Removed steps are archived: their events are kept and new ones rejected.</p>
          )}
          <button type="button" className="btn btn-outline cv-more" disabled={form.steps.length >= MAX_STEPS} onClick={() => set({ steps: [...form.steps, { key: '', name: '' }] })}>
            <Plus size={14} /> Add step
          </button>
        </LedgerSection>

        <LedgerSection title="Routes">
          <label className="choice-row">
            <input type="radio" className="radio" name="cv-routes" checked={!form.filtered} onChange={() => set({ filtered: false })} />
            Every route in this workspace
          </label>
          <label className="choice-row">
            <input type="radio" className="radio" name="cv-routes" checked={form.filtered} onChange={() => set({ filtered: true })} />
            Only chosen routes
          </label>
          {form.filtered && (
            <RoutePicker workspaceId={workspaceId} selected={form.routeIds} onChange={(routeIds) => set({ routeIds })} />
          )}
          {error('route_ids')}
        </LedgerSection>

        <LedgerSection title="Trust">
          <label className="switch-row">
            <span className="switch-row-text">Accept values only from servers</span>
            <input type="checkbox" role="switch" className="switch" checked={form.server_values_only} onChange={(e) => set({ server_values_only: e.target.checked })} />
          </label>
          <div className="field">
            <label className="field-label" htmlFor="cv-origins">Allowed origins, one per line</label>
            <textarea id="cv-origins" {...inputProps('allowed_origins')} rows={3} placeholder="https://shop.example" value={form.origins} onChange={(e) => set({ origins: e.target.value })} />
            {error('allowed_origins') || (
              <span className="field-hint">Leave empty to allow any site. Browser events can be forged, so use server events when values matter.</span>
            )}
          </div>
        </LedgerSection>

        <div className="form-actions">
          <button type="button" className="btn btn-outline" disabled={saving} onClick={() => navigate(existing ? `/conversions/${existing.id}` : '/conversions')}>Cancel</button>
          <button type="submit" className="btn btn-primary" disabled={saving}>
            {saving ? 'Saving...' : existing ? 'Save' : 'Create'}
          </button>
        </div>
      </form>

      {created && <SecretDialog secret={created.secret} onClose={() => navigate(`/conversions/${created.id}`)} />}
    </div>
  );
};

export default ConversionEditor;
