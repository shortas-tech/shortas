import React from 'react';
import { Link, useParams } from 'react-router-dom';
import { ArrowLeft, Globe, ListChecks } from 'lucide-react';
import { AdminDomainDetail, api, count } from '../api';
import DnsBadge from '../components/DnsBadge';
import OwnerLink from '../components/OwnerLink';
import { LoadState, PlanSuspended } from '../components/States';
import { useLoad } from '../components/useLoad';
import { dnsReason, nextCheck } from '../dns';

const Dns: React.FC<{ domain: AdminDomainDetail }> = ({ domain: d }) => {
  if (d.dnsStatus === 'shared') {
    return (
      <>
        <DnsBadge status="shared" />
        <p className="muted small">Trusted by the service's configuration.</p>
      </>
    );
  }
  const next = nextCheck(d);
  return (
    <>
      <div className="cell-row">
        <DnsBadge status={d.dnsStatus} />
        {d.dnsReason && <span>{dnsReason(d.dnsReason)}</span>}
      </div>
      {d.dnsStatus === 'failed' && (
        <p className="muted small">Links may still redirect while the domain points at the service.</p>
      )}
      <p className="muted small">
        Last check: {d.lastCheckAt ? new Date(d.lastCheckAt).toLocaleString() : 'none yet'}
        <br />
        Next check: <span className={next.late ? 'form-error' : undefined}>{next.text}</span>
      </p>
    </>
  );
};

const Certificate: React.FC<{ domain: AdminDomainDetail }> = ({ domain: d }) => {
  const { state, expiresAt } = d.certificate;
  const date = expiresAt ? new Date(expiresAt).toLocaleDateString() : '';
  // Something in front of the router may serve HTTPS for the service's own domains.
  const warning = d.dnsStatus !== 'shared' && (state === 'none' || state === 'expired');
  return (
    <>
      {state === 'valid' && <span className="badge badge-ok">Valid until {date}</span>}
      {state === 'expired' && <span className="badge badge-danger">Expired on {date}</span>}
      {state === 'none' && <span className="badge badge-warn">No certificate in the router</span>}
      {state === 'unknown' && <span className="badge badge-neutral">Unknown</span>}
      {warning && <p className="muted small">Visitors get a browser warning over HTTPS.</p>}
      {state === 'unknown' && <p className="muted small">The router's API did not answer. Reload to try again.</p>}
    </>
  );
};

/** One domain: each possible cause of a problem on its own. */
const DomainDetail: React.FC = () => {
  const { domainId = '' } = useParams();
  const { data: d, error, loading } = useLoad(() => api.domain(domainId), [domainId]);
  if (!d) return <LoadState error={error} loading={loading} />;

  return (
    <>
      <div>
        <Link to="/domains" className="back-link">
          <ArrowLeft size={14} aria-hidden="true" /> Domains
        </Link>
        <div className="detail-hero">
          <div className="page-header-main">
            <div className="detail-title-row">
              <h1 className="detail-title-mono">{d.name}</h1>
            </div>
            <div className="meta-strip">
              <span>Added {new Date(d.createdAt).toLocaleDateString()}</span>
              <span className="meta-dot">·</span>
              <Link to={`/routes?domain=${encodeURIComponent(d.name)}`}>{count(d.routes, 'route')}</Link>
            </div>
          </div>
        </div>
      </div>

      <section className="panel" aria-labelledby="domain-state-title">
        <div className="panel-header">
          <div className="panel-header-title">
            <Globe size={16} className="panel-header-icon" aria-hidden="true" />
            <h2 id="domain-state-title">State</h2>
          </div>
        </div>
        <div className="panel-body">
          <dl className="facts">
            <dt>DNS</dt>
            <dd>
              <Dns domain={d} />
            </dd>
            <dt>Certificate</dt>
            <dd>
              <Certificate domain={d} />
            </dd>
            <dt>Plan</dt>
            <dd>
              {d.planSuspended ? (
                <>
                  <PlanSuspended />
                  <p className="muted small">Its links don't redirect until the owner's plan allows the domain.</p>
                </>
              ) : (
                'Not suspended'
              )}
            </dd>
            <dt>Owner</dt>
            <dd>
              <OwnerLink of={d} none="None: a shared domain" />
              {d.ownerBlocked && (
                <p className="muted small">Links in workspaces they own don't redirect. Others on this domain do.</p>
              )}
            </dd>
          </dl>
        </div>
      </section>

      {d.dnsStatus !== 'shared' && (
        <section className="panel" aria-labelledby="domain-records-title">
          <div className="panel-header">
            <div className="panel-header-title">
              <ListChecks size={16} className="panel-header-icon" aria-hidden="true" />
              <h2 id="domain-records-title">DNS records it needs</h2>
            </div>
          </div>
          <div className="panel-body">
            {d.records ? (
              <dl className="facts">
                <dt>TXT name</dt>
                <dd className="mono">{d.records.txtName}</dd>
                <dt>TXT value</dt>
                <dd className="mono">{d.records.txtValue ?? '—'}</dd>
                <dt>A, one of</dt>
                <dd className="mono">{d.records.ipv4.join(', ') || '—'}</dd>
                {d.records.ipv6.length > 0 && (
                  <>
                    <dt>AAAA, if any, one of</dt>
                    <dd className="mono">{d.records.ipv6.join(', ')}</dd>
                  </>
                )}
              </dl>
            ) : (
              <p className="muted small">
                The records can't be shown now: the verification service did not answer. Reload to try again.
              </p>
            )}
          </div>
        </section>
      )}
    </>
  );
};

export default DomainDetail;
