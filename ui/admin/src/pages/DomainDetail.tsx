import React from 'react';
import { Link, useParams } from 'react-router-dom';
import { AdminDomainDetail, api, count } from '../api';
import Address from '../components/Address';
import DnsBadge from '../components/DnsBadge';
import Fact from '../components/Fact';
import LedgerSection from '../components/LedgerSection';
import OwnerLink from '../components/OwnerLink';
import PageHeader from '../components/PageHeader';
import { LoadState, PlanSuspended } from '../components/States';
import StatusLabel from '../components/StatusLabel';
import { useLoad } from '../components/useLoad';
import { dnsReason, nextCheck } from '../dns';

const Dns: React.FC<{ domain: AdminDomainDetail }> = ({ domain: d }) => {
  if (d.dns_status === 'shared') {
    return (
      <>
        <DnsBadge status="shared" />
        <p className="ledger-detail">Trusted by the service's configuration.</p>
      </>
    );
  }
  const next = nextCheck(d);
  return (
    <>
      <div className="row">
        <DnsBadge status={d.dns_status} />
        {d.dns_reason && <span>{dnsReason(d.dns_reason)}</span>}
      </div>
      {d.dns_status === 'failed' && (
        <p className="ledger-detail">Links may still redirect while the domain points at the service.</p>
      )}
      <p className="ledger-detail">
        Last check: {d.last_check_at ? new Date(d.last_check_at).toLocaleString() : 'none yet'}
        <br />
        Next check: <span className={next.late ? 'strong' : undefined}>{next.text}</span>
      </p>
    </>
  );
};

const Certificate: React.FC<{ domain: AdminDomainDetail }> = ({ domain: d }) => {
  const { state, expires_at: expiresAt } = d.certificate;
  const date = expiresAt ? new Date(expiresAt).toLocaleDateString() : '';
  // Something in front of the router may serve HTTPS for the service's own domains.
  const warning = d.dns_status !== 'shared' && (state === 'none' || state === 'expired');
  return (
    <>
      {state === 'valid' && <StatusLabel tone="good">Valid until {date}</StatusLabel>}
      {state === 'expired' && <StatusLabel tone="bad">Expired on {date}</StatusLabel>}
      {state === 'none' && <StatusLabel tone="wait">No certificate in the router</StatusLabel>}
      {state === 'unknown' && <StatusLabel>Unknown</StatusLabel>}
      {warning && <p className="ledger-detail">Visitors get a browser warning over HTTPS.</p>}
      {state === 'unknown' && <p className="ledger-detail">The router's API did not answer. Reload to try again.</p>}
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
      <PageHeader
        title={d.name}
        address
        back={{ to: '/domains', label: 'Domains' }}
        facts={[
          `Added ${new Date(d.created_at).toLocaleDateString()}`,
          <Link to={`/routes?domain=${encodeURIComponent(d.name)}`}>{count(d.routes, 'route')}</Link>,
        ]}
      />

      <LedgerSection id="domain-state-title" title="State">
        <dl className="facts">
          <Fact term="DNS">
            <Dns domain={d} />
          </Fact>
          <Fact term="Certificate">
            <Certificate domain={d} />
          </Fact>
          <Fact term="Plan">
            {d.plan_suspended ? (
              <>
                <PlanSuspended />
                <p className="ledger-detail">Its links don't redirect until the owner's plan allows the domain.</p>
              </>
            ) : (
              'Not suspended'
            )}
          </Fact>
          <Fact term="Owner">
            <OwnerLink of={d} none="None: a shared domain" />
            {d.owner_blocked && (
              <p className="ledger-detail">Links in workspaces they own don't redirect. Others on this domain do.</p>
            )}
          </Fact>
        </dl>
      </LedgerSection>

      {d.dns_status !== 'shared' && (
        <LedgerSection id="domain-records-title" title="DNS records it needs">
          {d.records ? (
            <dl className="facts">
              <Fact term="TXT name">
                <Address>{d.records.txt_name}</Address>
              </Fact>
              <Fact term="TXT value">
                <Address>{d.records.txt_value ?? '—'}</Address>
              </Fact>
              {d.records.target_name && (
                <Fact term="CNAME, recommended">
                  <Address>{d.records.target_name}</Address>
                </Fact>
              )}
              <Fact term="A, one of">
                <Address>{d.records.ipv4.join(', ') || '—'}</Address>
              </Fact>
              {d.records.ipv6.length > 0 && (
                <Fact term="AAAA, if any, one of">
                  <Address>{d.records.ipv6.join(', ')}</Address>
                </Fact>
              )}
            </dl>
          ) : (
            <p className="ledger-empty">
              The records can't be shown now: the verification service did not answer. Reload to try again.
            </p>
          )}
        </LedgerSection>
      )}
    </>
  );
};

export default DomainDetail;
