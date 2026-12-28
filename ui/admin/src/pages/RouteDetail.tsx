import React, { useState } from 'react';
import { Link, useParams } from 'react-router-dom';
import { api, shortUrl } from '../api';
import Address, { AddressLink } from '../components/Address';
import Fact from '../components/Fact';
import LedgerSection from '../components/LedgerSection';
import Notice from '../components/Notice';
import PageHeader from '../components/PageHeader';
import { LoadState } from '../components/States';
import { useLoad } from '../components/useLoad';
import ReasonDialog from '../components/ReasonDialog';
import AuditHistory from '../components/AuditHistory';
import { checkTimes, DecisionDialog, Evidence, Outcome, unblockConsequence } from '../components/Safety';
import { StatusBadge } from './Routes';

/** One route: how it is served, its blocks and history. */
const RouteDetail: React.FC = () => {
  const { routeId = '' } = useParams();
  const [round, setRound] = useState(0);
  const route = useLoad(() => api.route(routeId), [routeId, round]);
  const [dialog, setDialog] = useState<'block' | 'unblock' | 'allow' | 'keep' | null>(null);
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const done = (result: Outcome) => {
    setOutcome(result);
    setRound((n) => n + 1);
  };

  if (route.error || !route.data) return <LoadState error={route.error} loading />;

  const r = route.data;
  const url = shortUrl(r);
  const blockedByAdmin = !!r.admin_blocked_at;
  const safetyBlocked = r.safety_blocked ?? r.status === 'safety';
  const planSuspended = r.plan_suspended ?? r.status === 'plan';
  const allowed = r.safety?.decision === 'allowed';

  return (
    <>
      <PageHeader
        title={url}
        address
        back={{ to: '/routes', label: 'Routes' }}
        labels={<StatusBadge route={r} />}
      >
        {safetyBlocked && (
          <button type="button" className="btn" onClick={() => setDialog('allow')}>
            Allow route
          </button>
        )}
        {safetyBlocked && r.safety?.waiting_since && !blockedByAdmin && (
          <button type="button" className="btn" onClick={() => setDialog('keep')}>
            Keep blocked
          </button>
        )}
        {!blockedByAdmin && (
          <button type="button" className="btn btn-danger-outline" onClick={() => setDialog('block')}>
            Block route
          </button>
        )}
      </PageHeader>

      {outcome && (
        <Notice
          key={round}
          tone={outcome.ok ? 'good' : 'wait'}
          role={outcome.ok ? 'status' : 'alert'}
          takeFocus={!dialog}
        >
          {outcome.text}
        </Notice>
      )}
      {blockedByAdmin && (
        <Notice
          tone="bad"
          action={
            // Allowing a route lifts both blocks at once.
            !safetyBlocked && (
              <button type="button" className="btn" onClick={() => setDialog('unblock')}>
                Unblock route
              </button>
            )
          }
        >
          <strong>Blocked by administrator</strong>
          <p>
            {new Date(r.admin_blocked_at!).toLocaleString()} by {r.admin_blocked_by_email ?? r.admin_blocked_by}:{' '}
            {r.admin_block_reason}
          </p>
        </Notice>
      )}
      {r.owner_blocked && (
        <Notice tone="bad">
          The workspace's {r.owner_id ? <Link to={`/users/${encodeURIComponent(r.owner_id)}`}>Owner</Link> : 'Owner'} is
          blocked, so the route is served as blocked.
        </Notice>
      )}
      {planSuspended && <Notice tone="wait">Suspended by the Owner's plan: that lifts only with the plan.</Notice>}

      {(safetyBlocked || allowed) && (
        <LedgerSection id="safety-title" title="Safety check" summary={checkTimes(r.safety)}>
          <div className="ledger-body stack">
            <Evidence safety={r.safety} />
            {r.safety?.decision && r.safety.decided_at && (
              <div>
                <strong>{allowed ? 'Allowed by administrator' : 'Kept blocked by administrator'}</strong>
                <p className="ledger-detail">
                  {new Date(r.safety.decided_at).toLocaleString()} by {r.safety.decided_by_email ?? r.safety.decided_by}:{' '}
                  {r.safety.decision_reason}
                </p>
              </div>
            )}
          </div>
        </LedgerSection>
      )}

      <LedgerSection id="route-details-title" title="Route details">
        <dl className="facts">
          <Fact term="Destination">{r.dest ? <Address>{r.dest}</Address> : '—'}</Fact>
          <Fact term="Workspace">
            {r.workspace_id ? <Link to={`/workspaces/${r.workspace_id}`}>{r.workspace ?? r.workspace_id}</Link> : '—'}
          </Fact>
          <Fact term="Domain">
            {r.domain_id ? (
              <AddressLink to={`/domains/${r.domain_id}`}>{r.domain ?? r.domain_id}</AddressLink>
            ) : (
              '—'
            )}
          </Fact>
          <Fact term="Owner">
            {r.owner_id ? <Link to={`/users/${encodeURIComponent(r.owner_id)}`}>{r.owner_email ?? r.owner_id}</Link> : '—'}
          </Fact>
          <Fact term="Created">{new Date(r.created_at).toLocaleString()}</Fact>
        </dl>
      </LedgerSection>

      <AuditHistory targetType="route" targetId={r.id} refreshKey={round} />

      {dialog === 'block' && (
        <ReasonDialog
          title={`Block ${url}`}
          consequence="The route and its variants stop redirecting within a minute; visitors see the blocked page. A passing safety check or a plan change will not lift it."
          action="Block route"
          danger
          onConfirm={async (reason) => {
            await api.blockRoute(r.id, reason);
            done({ ok: true, text: 'Route blocked' });
          }}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog === 'unblock' && (
        <ReasonDialog
          title={`Unblock ${url}`}
          consequence={unblockConsequence(r)}
          action="Unblock route"
          onConfirm={async (reason) => {
            await api.unblockRoute(r.id, reason);
            done({ ok: true, text: 'Route unblocked' });
          }}
          onClose={() => setDialog(null)}
        />
      )}
      {(dialog === 'allow' || dialog === 'keep') && (
        <DecisionDialog route={r} decision={dialog} onDone={done} onClose={() => setDialog(null)} />
      )}
    </>
  );
};

export default RouteDetail;
