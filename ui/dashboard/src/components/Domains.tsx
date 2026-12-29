import React, { useState, useEffect, useRef } from 'react';
import { AlertCircle, Check, CheckCircle, ChevronDown, ChevronUp, Clock, Copy, ExternalLink, Plus, RefreshCw, Search, Settings, Trash2 } from 'lucide-react';
import { apiService, DomainCertificateDto, DomainDto, DnsConfigDto, DomainVerificationStatus } from '../services/api';
import { useAlert } from '../contexts/AlertContext';
import LoadingSpinner from './LoadingSpinner';
import ActionsMenu from './ActionsMenu';
import Dialog from './Dialog';
import LedgerSection, { LoadError } from './LedgerSection';
import './DesignSystem.css';
import './Domains.css';
import { useWorkspace } from '../contexts/WorkspaceContext';
import { useEntitlement } from '../hooks/useEntitlement';
import { LockMark, SuspendedBadge, UpgradeHint } from './plans/PlanHints';

interface CustomPagesState {
  indexUrl: string;
  notFoundUrl: string;
}

const CERTIFICATE_POLL_MS = 10_000;

const NO_CERTIFICATE_HINT = "browsers warn your visitors. We keep trying. If the domain has a CAA record, it must allow letsencrypt.org.";

/** What to say about a certificate that browsers don't accept. */
const CERTIFICATE_NOTES: Partial<Record<DomainCertificateDto['state'], { mod: string; label: string; note: string }>> = {
  issuing: {
    mod: 'wait',
    label: 'Issuing certificate',
    note: 'Links open without a browser warning once the certificate is ready, usually within two minutes.',
  },
  failed: { mod: 'bad', label: 'No certificate', note: `We couldn't get a certificate, so ${NO_CERTIFICATE_HINT}` },
  expired: { mod: 'bad', label: 'Certificate expired', note: `We couldn't renew the certificate, so ${NO_CERTIFICATE_HINT}` },
};

const Domains: React.FC = () => {
  const { showToast, showConfirm } = useAlert();
  const [domains, setDomains] = useState<DomainDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [searchTerm, setSearchTerm] = useState('');
  const [showModal, setShowModal] = useState(false);
  const [formName, setFormName] = useState('');
  const [saving, setSaving] = useState(false);
  /** What the user opened or closed; the rest is open while not verified. */
  const [dnsChoice, setDnsChoice] = useState<Record<string, boolean>>({});
  const [verifyingDomains, setVerifyingDomains] = useState<Set<string>>(new Set());
  const [dnsConfig, setDnsConfig] = useState<DnsConfigDto | null>(null);
  const [dnsConfigLoading, setDnsConfigLoading] = useState(false);
  const [dnsConfigError, setDnsConfigError] = useState(false);
  const [copiedRecord, setCopiedRecord] = useState<string | null>(null);

  // Custom pages modal state
  const [showCustomPagesModal, setShowCustomPagesModal] = useState(false);
  const [selectedDomainForCustomPages, setSelectedDomainForCustomPages] = useState<DomainDto | null>(null);
  const [customPagesState, setCustomPagesState] = useState<CustomPagesState>({
    indexUrl: '',
    notFoundUrl: '',
  });
  const [loadingCustomPages, setLoadingCustomPages] = useState(false);
  const [savingCustomPages, setSavingCustomPages] = useState(false);
  const domainLimit = useEntitlement('custom_domains');
  const { refreshEntitlements } = useWorkspace();

  useEffect(() => {
    fetchDomains();
  }, []);

  const lastLoad = useRef(0);
  /** An answer that a later one has overtaken is dropped. */
  const loadDomains = async () => {
    const load = ++lastLoad.current;
    const response = await apiService.domains.list({ page: 1, page_size: 100 });
    if (load === lastLoad.current) setDomains(response.data);
  };

  const fetchDomains = async () => {
    // `loading` starts true and covers the first load only: reloads after
    // an edit keep the list on screen instead of flashing the page spinner.
    try {
      setError(null);
      await loadDomains();
    } catch (err) {
      console.error('Failed to fetch domains:', err);
      setError('Failed to load domains. Please try again.');
    } finally {
      setLoading(false);
    }
  };

  const issuing = domains.some((d) => d.certificate?.state === 'issuing');
  useEffect(() => {
    if (!issuing) return;
    // Quiet: a failed refresh leaves the page as it is.
    const refresh = () => loadDomains().catch((err) => console.error('Failed to refresh domains:', err));
    const timer = setInterval(refresh, CERTIFICATE_POLL_MS);
    return () => clearInterval(timer);
  }, [issuing]);

  const fetchDnsConfig = async () => {
    if (dnsConfig || dnsConfigLoading) return;
    setDnsConfigLoading(true);
    setDnsConfigError(false);
    try {
      const config = await apiService.domains.getDnsConfig();
      setDnsConfig(config);
    } catch (err) {
      // No hardcoded fallback: showing a stale IP would have users set an A
      // record that can never pass verification.
      console.error('Failed to fetch DNS config:', err);
      setDnsConfigError(true);
    } finally {
      setDnsConfigLoading(false);
    }
  };

  const handleCreate = () => {
    setFormName('');
    setShowModal(true);
  };

  const handleSave = async () => {
    const name = formName.trim().toLowerCase();
    if (!name) return;

    setSaving(true);
    try {
      await apiService.domains.create({ name });
      await Promise.all([fetchDomains(), refreshEntitlements?.()]);
      setShowModal(false);
      setFormName('');
    } catch (err: any) {
      console.error('Failed to save domain:', err);
      showToast(err.response?.data?.message || 'Failed to create domain.', 'error');
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (domain: DomainDto) => {
    let warning: string;
    try {
      const affected = await apiService.domains.listConversions(domain.id);
      warning = affected.length
        ? ` These conversions will stop receiving events: ${affected.map((c) => c.name).join(', ')}.`
        : '';
    } catch (err) {
      console.error('Failed to check conversions:', err);
      warning = ' Conversions using it could not be checked; any will stop receiving events.';
    }
    const confirmed = await showConfirm(
      `Delete "${domain.name}"? Routes using this domain will be affected.${warning}`,
      'Delete domain',
      { confirmLabel: 'Delete', variant: 'danger' }
    );
    if (!confirmed) return;
    try {
      await apiService.domains.delete(domain.id);
      await fetchDomains();
    } catch (err: any) {
      console.error('Failed to delete domain:', err);
      showToast(err.response?.data?.message || 'Failed to delete domain.', 'error');
    }
  };

  const handleVerify = async (domain: DomainDto) => {
    setVerifyingDomains(prev => new Set(prev).add(domain.id));
    try {
      await apiService.domains.triggerVerification(domain.id);
      await fetchDomains();
    } catch (err: any) {
      console.error('Failed to verify domain:', err);
      showToast(err.response?.data?.message || 'Failed to verify domain.', 'error');
    } finally {
      setVerifyingDomains(prev => {
        const next = new Set(prev);
        next.delete(domain.id);
        return next;
      });
    }
  };

  const handleCopy = (domain: DomainDto) => {
    navigator.clipboard.writeText(domain.name);
    showToast('Domain name copied', 'success');
  };

  const handleCopyRecord = (value: string, key: string) => {
    navigator.clipboard.writeText(value);
    setCopiedRecord(key);
    setTimeout(() => setCopiedRecord(null), 1500);
  };

  // Shared domains need no DNS setup.
  const isDnsOpen = (domain: DomainDto) =>
    !domain.is_shared && (dnsChoice[domain.id] ?? domain.verification_status !== 'Verified');
  const anyDnsOpen = domains.some(isDnsOpen);
  useEffect(() => {
    if (anyDnsOpen) fetchDnsConfig();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [anyDnsOpen]);

  const closeCustomPages = () => {
    setShowCustomPagesModal(false);
    setSelectedDomainForCustomPages(null);
  };

  // Custom pages handlers
  const handleOpenCustomPages = async (domain: DomainDto) => {
    setSelectedDomainForCustomPages(domain);
    setCustomPagesState({ indexUrl: '', notFoundUrl: '' });
    setShowCustomPagesModal(true);
    setLoadingCustomPages(true);

    try {
      const customPages = await apiService.domains.getCustomPages(domain.name);
      setCustomPagesState({
        indexUrl: customPages.custom_index_url || '',
        notFoundUrl: customPages.custom_not_found_url || '',
      });
    } catch (err) {
      console.error('Failed to load custom pages:', err);
      showToast('Failed to load custom page settings.', 'error');
    } finally {
      setLoadingCustomPages(false);
    }
  };

  const handleSaveCustomPages = async () => {
    if (!selectedDomainForCustomPages) return;

    setSavingCustomPages(true);

    try {
      await apiService.domains.updateCustomPages(selectedDomainForCustomPages.name, {
        custom_index_url: customPagesState.indexUrl.trim() || null,
        custom_not_found_url: customPagesState.notFoundUrl.trim() || null,
      });

      closeCustomPages();
      showToast('Custom page settings saved successfully.', 'success');
    } catch (err: any) {
      console.error('Failed to save custom pages:', err);
      showToast(err.response?.data?.message || 'Failed to save custom page settings.', 'error');
    } finally {
      setSavingCustomPages(false);
    }
  };

  const isValidUrl = (url: string): boolean => {
    if (!url.trim()) return true; // Empty is valid (means no custom page)
    try {
      new URL(url);
      return true;
    } catch {
      return false;
    }
  };

  // Own domains the plan keeps active: what a suspended one can swap with.
  const activeOwn = domains.filter((d) => !d.is_shared && !d.suspended_by_plan);

  const handleSwap = async (domain: DomainDto, withId: string) => {
    try {
      await apiService.plans.swapDomain(domain.id, withId);
      showToast(`${domain.name} will serve links again shortly. The domain you chose is now suspended.`, 'success');
      await Promise.all([fetchDomains(), refreshEntitlements?.()]);
    } catch (err: any) {
      showToast(err.response?.data?.message || 'Failed to swap domains', 'error');
    }
  };

  const addButton = (
    <button
      type="button"
      className="btn btn-primary"
      onClick={handleCreate}
      disabled={domainLimit.locked}
      title={domainLimit.locked ? 'Your plan allows no more custom domains' : undefined}
    >
      <Plus size={16} />
      Add Domain
      {domainLimit.locked && <LockMark entitlement="custom_domains" />}
    </button>
  );

  const statusLabel = (status: DomainVerificationStatus) => {
    const [mod, Icon] = status === 'Verified'
      ? ['good', CheckCircle] as const
      : status === 'Failed' ? ['bad', AlertCircle] as const : ['wait', Clock] as const;
    return (
      <span className={`status-label ${mod}`}>
        <Icon size={12} aria-hidden="true" />
        {status === 'Verified' || status === 'Failed' ? status : 'Pending'}
      </span>
    );
  };

  const formatVerificationReason = (reason: string): string => {
    const reasonMap: Record<string, string> = {
      'not_checked': 'Verification pending',
      'txt_record_valid': 'TXT record verified',
      'txt_record_missing': 'TXT record not found',
      'txt_record_mismatch': 'TXT record value incorrect',
      'a_record_valid': 'A record verified',
      'a_record_invalid': 'Domain points to another address',
      'a_record_missing': 'Domain doesn\'t point to our servers yet',
      'aaaa_record_invalid': 'AAAA record points to wrong IP',
      'dns_timeout': 'DNS lookup timed out',
      'shared_domain': 'Shared domain',
    };
    return reasonMap[reason] || reason;
  };

  const filteredDomains = domains.filter(d =>
    d.name.toLowerCase().includes(searchTerm.toLowerCase())
  );

  if (loading) return <div className="container"><LoadingSpinner message="Loading domains..." /></div>;

  if (error) {
    return (
      <div className="container">
        <LoadError title="Error Loading Domains" message={error} onRetry={() => { setLoading(true); fetchDomains(); }} />
      </div>
    );
  }

  /** A value of a DNS record with a button that copies it. */
  const copyable = (value: string, key: string, what: string) => (
    <span className="dom-dns-value">
      <span className="address">{value}</span>
      <button
        type="button"
        className={`row-btn${copiedRecord === key ? ' copied' : ''}`}
        onClick={() => handleCopyRecord(value, key)}
        title="Copy"
        aria-label={copiedRecord === key ? `${what} copied` : `Copy ${what}`}
      >
        {copiedRecord === key ? <Check size={14} aria-hidden="true" /> : <Copy size={14} aria-hidden="true" />}
      </button>
    </span>
  );

  const dnsRecord = (type: string, purpose: string, name: React.ReactNode, values: React.ReactNode, testId: string) => (
    <tr role="row" data-testid={testId}>
      <td role="cell" className="dom-dns-type">
        <strong>{type}</strong>
        <span className="ledger-detail">{purpose}</span>
      </td>
      <td role="cell" data-label="Name">{name}</td>
      <td role="cell" data-label="Value"><div>{values}</div></td>
    </tr>
  );

  const dnsRecords = (domain: DomainDto, config: DnsConfigDto) => {
    const address = (ip: string, type: string, idx: number) => (
      <React.Fragment key={ip}>{copyable(ip, `${type}-${domain.id}-${idx}`, `${type} record value`)}</React.Fragment>
    );
    const name = <span className="address">{domain.name}</span>;
    const target = config.target_name;
    const addressRecords = (
      <>
        {dnsRecord('A', 'Points the domain to our servers', name, config.allowed_ipv4.map((ip, i) => address(ip, 'A', i)), 'dns-a')}
        {config.allowed_ipv6.length > 0 &&
          dnsRecord('AAAA', 'IPv6 support, optional', name, config.allowed_ipv6.map((ip, i) => address(ip, 'AAAA', i)), 'dns-aaaa')}
      </>
    );
    return (
      <>
        <table className="ledger-table stacks" role="table" aria-label={`DNS records for ${domain.name}`}>
          <thead>
            <tr role="row">
              <th role="columnheader">Type</th>
              <th role="columnheader">Name</th>
              <th role="columnheader">Value</th>
            </tr>
          </thead>
          <tbody>
            {dnsRecord(
              'TXT',
              'Ownership verification',
              copyable(`${config.txt_record_name}.${domain.name}`, `txt-name-${domain.id}`, 'TXT record name'),
              <>
                {domain.txt_challenge_value
                  ? copyable(domain.txt_challenge_value, `txt-value-${domain.id}`, 'TXT record value')
                  : <span>Remove and re-add this domain to get its verification record</span>}
                <p className="field-hint">
                  This TXT record proves you own the domain. It stays the same if you remove and re-add the domain with
                  the same account email.
                </p>
              </>,
              'dns-txt'
            )}
            {target
              ? dnsRecord('CNAME', 'Points the domain to our servers', name, copyable(target, `cname-${domain.id}`, 'CNAME record value'), 'dns-cname')
              : addressRecords}
          </tbody>
        </table>
        {target ? (
          <div className="dom-dns-root">
            <h4 className="field-label">For a root domain, such as example.com</h4>
            <p className="field-hint">
              A root domain can't have a CNAME record. If your DNS provider offers <strong>ALIAS</strong>,{' '}
              <strong>ANAME</strong> or <strong>CNAME flattening</strong>, use that with the same value. Only if it
              offers none of them, create {config.allowed_ipv4.length > 1 ? 'an A record for each of these addresses' : 'an A record with this address'}
              . You would have to change it yourself if our address ever changes.
            </p>
            <div data-testid="dns-a">
              {config.allowed_ipv4.map((ip, i) => address(ip, 'A', i))}
            </div>
            {config.allowed_ipv6.length > 0 && (
              <div data-testid="dns-aaaa">
                <p className="field-hint">For IPv6, optional, an AAAA record with:</p>
                {config.allowed_ipv6.map((ip, i) => address(ip, 'AAAA', i))}
              </div>
            )}
          </div>
        ) : (
          <p className="field-hint">
            {config.allowed_ipv4.length > 1
              ? 'Add an A record for each IP above (recommended, for redundancy), or at least one of them. Verification passes when at least one A record points to one of these IPs.'
              : 'This A record routes traffic to our servers.'}
          </p>
        )}
      </>
    );
  };

  const dnsPanel = (domain: DomainDto) => (
    <>
      <button
        type="button"
        className="dom-dns-toggle"
        aria-expanded={isDnsOpen(domain)}
        onClick={() => setDnsChoice((prev) => ({ ...prev, [domain.id]: !isDnsOpen(domain) }))}
      >
        DNS Configuration Instructions
        {isDnsOpen(domain) ? <ChevronUp size={14} aria-hidden="true" /> : <ChevronDown size={14} aria-hidden="true" />}
      </button>
      {isDnsOpen(domain) && (
        <div className="dom-dns">
          {dnsConfig ? (
            dnsRecords(domain, dnsConfig)
          ) : dnsConfigError && !dnsConfigLoading ? (
            <p className="field-hint">
              Couldn't load the DNS configuration.{' '}
              <button type="button" className="link-btn" onClick={fetchDnsConfig}>Retry</button>
            </p>
          ) : (
            <p className="field-hint">Loading DNS configuration...</p>
          )}
        </div>
      )}
    </>
  );

  const domainRow = (domain: DomainDto) => {
    const verifying = verifyingDomains.has(domain.id);
    const reason = domain.verification_status !== 'Verified' && domain.verification_reason
      ? formatVerificationReason(domain.verification_reason)
      : null;
    const certificate = domain.certificate && CERTIFICATE_NOTES[domain.certificate.state];
    const CertificateIcon = certificate?.mod === 'wait' ? Clock : AlertCircle;
    return (
      <li key={domain.id} className="dom-item">
        <div className="ledger-row wraps dom-row">
          <div className="ledger-row-main">
            <div className="ledger-row-head">
              <h4 className="ledger-name address" title={domain.name}>{domain.name}</h4>
              {statusLabel(domain.verification_status)}
              {certificate && (
                <span className={`status-label ${certificate.mod}`}>
                  <CertificateIcon size={12} aria-hidden="true" />
                  {certificate.label}
                </span>
              )}
              {domain.suspended_by_plan && (
                <SuspendedBadge title="Its links are served as blocked: your plan allows fewer custom domains." />
              )}
            </div>
            <div className="ledger-detail">
              {reason && <><span>{reason}</span> · </>}
              ID <span className="address">{domain.id}</span>
            </div>
            {certificate && <p className="field-hint">{certificate.note}</p>}
          </div>
          <div className="ledger-row-actions">
            {domain.suspended_by_plan && activeOwn.length > 0 && (
              <select
                className="form-control form-control-sm"
                aria-label={`Make ${domain.name} active in place of`}
                value=""
                onChange={(e) => e.target.value && handleSwap(domain, e.target.value)}
              >
                <option value="">Swap with…</option>
                {activeOwn.map((d) => <option key={d.id} value={d.id}>{d.name}</option>)}
              </select>
            )}
            <button
              type="button"
              className="btn btn-outline btn-sm"
              onClick={() => handleVerify(domain)}
              title="Verify domain"
              disabled={verifying}
            >
              <RefreshCw size={14} className={verifying ? 'icon-spin' : undefined} aria-hidden="true" />
              Verify
            </button>
            <button
              type="button"
              className="btn btn-outline btn-sm"
              onClick={() => handleOpenCustomPages(domain)}
              title="Custom pages (index & 404)"
            >
              <Settings size={14} aria-hidden="true" />
              Custom pages
            </button>
            <ActionsMenu
              name={domain.name}
              groups={[
                {
                  actions: [
                    { key: 'copy', label: 'Copy domain name', icon: <Copy size={14} />, onSelect: () => handleCopy(domain) },
                    {
                      key: 'open',
                      label: 'Open in browser',
                      icon: <ExternalLink size={14} />,
                      onSelect: () => window.open(`https://${domain.name}`, '_blank'),
                    },
                  ],
                },
                {
                  actions: [
                    { key: 'delete', label: 'Delete domain', icon: <Trash2 size={14} />, danger: true, onSelect: () => handleDelete(domain) },
                  ],
                },
              ]}
            />
          </div>
        </div>
        {!domain.is_shared && dnsPanel(domain)}
      </li>
    );
  };

  const customPageField = (key: keyof CustomPagesState, label: string, placeholder: string, hint: string) => {
    const wrong = !isValidUrl(customPagesState[key]);
    return (
      <div className="field">
        <label className="field-label" htmlFor={`custom-page-${key}`}>{label} (optional)</label>
        <input
          id={`custom-page-${key}`}
          type="url"
          className={`form-control${wrong ? ' invalid' : ''}`}
          aria-invalid={wrong || undefined}
          aria-describedby={`custom-page-${key}-note`}
          value={customPagesState[key]}
          onChange={(e) => setCustomPagesState((prev) => ({ ...prev, [key]: e.target.value }))}
          placeholder={placeholder}
          disabled={savingCustomPages}
        />
        <p id={`custom-page-${key}-note`} className={wrong ? 'field-error' : 'field-hint'}>
          {wrong ? 'Please enter a valid URL.' : hint}
        </p>
      </div>
    );
  };

  return (
    <div className="container">
      <div className="page-header">
        <div className="page-title-section">
          <h1 className="page-title">Domains</h1>
          <p className="page-subtitle">Connect and verify custom domains for your short links</p>
        </div>
        <div className="page-actions">{addButton}</div>
      </div>

      {domainLimit.locked && (
        <UpgradeHint
          entitlement="custom_domains"
          message={domainLimit.value
            ? `Your plan allows ${domainLimit.value} custom domain${domainLimit.value === 1 ? '' : 's'}, and ${domainLimit.used ?? 0} are in use.`
            : 'Custom domains are not included in your plan. Shared domains stay available.'}
        />
      )}

      <div className="toolbar">
        <div className="search-box list-search">
          <Search size={15} aria-hidden="true" />
          <input
            type="text"
            placeholder="Search domains..."
            aria-label="Search domains"
            value={searchTerm}
            onChange={(e) => setSearchTerm(e.target.value)}
          />
        </div>
      </div>

      <LedgerSection
        title="Your domains"
        summary={`${filteredDomains.length} domain${filteredDomains.length !== 1 ? 's' : ''}`}
      >
        {filteredDomains.length > 0 ? (
          <ul className="ledger-rows">{filteredDomains.map(domainRow)}</ul>
        ) : (
          <div className="ledger-empty">
            <h4 className="ledger-title">{searchTerm ? 'No matches' : 'No domains yet'}</h4>
            {searchTerm
              ? 'Try a different search term.'
              : 'Add your first custom domain to start creating short links.'}
          </div>
        )}
      </LedgerSection>

      {showModal && (
        <Dialog
          title="Add Domain"
          busy={saving}
          onClose={() => setShowModal(false)}
          footer={
            <>
              <button type="button" className="btn btn-outline" onClick={() => setShowModal(false)} disabled={saving}>
                Cancel
              </button>
              <button type="button" className="btn btn-primary" onClick={handleSave} disabled={saving || !formName.trim()}>
                {saving ? 'Adding...' : 'Add Domain'}
              </button>
            </>
          }
        >
          <div className="field">
            <label className="field-label" htmlFor="domain-name">Domain name</label>
            <input
              id="domain-name"
              type="text"
              inputMode="url"
              autoCapitalize="none"
              className="form-control"
              aria-describedby="domain-name-note"
              value={formName}
              onChange={(e) => setFormName(e.target.value.toLowerCase())}
              onKeyDown={(e) => e.key === 'Enter' && handleSave()}
              placeholder="links.example.com"
              autoFocus
              disabled={saving}
            />
            <p id="domain-name-note" className="field-hint">
              Enter the fully qualified domain name. It will be lowercased automatically.
            </p>
          </div>
          <div className="dom-steps">
            <h4 className="field-label">After adding your domain</h4>
            <ol>
              <li>Add the <code>TXT</code> record shown under the domain to verify ownership.</li>
              <li>Add the record shown below it, which points the domain to our servers.</li>
              <li>Click Verify to check your DNS configuration.</li>
            </ol>
          </div>
        </Dialog>
      )}

      {showCustomPagesModal && selectedDomainForCustomPages && (
        <Dialog
          title={`Custom Pages for ${selectedDomainForCustomPages.name}`}
          busy={savingCustomPages}
          onClose={closeCustomPages}
          footer={
            <>
              <button type="button" className="btn btn-outline" onClick={closeCustomPages} disabled={savingCustomPages}>
                Cancel
              </button>
              <button
              className="btn btn-primary"
              onClick={handleSaveCustomPages}
              disabled={
                savingCustomPages ||
                loadingCustomPages ||
                Boolean(customPagesState.indexUrl && !isValidUrl(customPagesState.indexUrl)) ||
                Boolean(customPagesState.notFoundUrl && !isValidUrl(customPagesState.notFoundUrl))
              }
            >
              {savingCustomPages ? 'Saving...' : 'Save'}
            </button>
            </>
          }
        >
          {loadingCustomPages ? (
            <p className="field-hint">Loading custom page settings...</p>
          ) : (
            <div className="dialog-fields">
              {customPageField('indexUrl', 'Custom Index Page', 'https://example.com/welcome', 'Users visiting the root of this domain will be redirected to this URL.')}
              {customPageField('notFoundUrl', 'Custom 404 Page', 'https://example.com/not-found', 'Users visiting non-existent paths on this domain will be redirected to this URL.')}
              <p className="field-hint">
                Leave fields empty to use the default pages. Custom pages are implemented as redirect routes.
              </p>
            </div>
          )}
        </Dialog>
      )}
    </div>
  );
};

export default Domains;
