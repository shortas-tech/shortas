import React, { useState } from 'react';
import { Link, useParams } from 'react-router-dom';
import {
  AlertCircle,
  AlertTriangle,
  ArrowLeft,
  CheckCircle2,
  Link2,
  ShieldAlert,
  ShieldCheck,
} from 'lucide-react';
import { api, shortUrl } from '../api';
import { useLoad } from '../components/useLoad';
import ReasonDialog from '../components/ReasonDialog';
import AuditHistory from '../components/AuditHistory';
import { DecisionDialog, Evidence, Outcome, unblockConsequence } from '../components/Safety';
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

  if (route.error) {
    return (
      <div className="alert alert-error" role="alert">
        <AlertCircle size={16} aria-hidden="true" />
        <span>{route.error}</span>
      </div>
    );
  }
  if (!route.data) {
    return (
      <div className="loading-state">
        <span className="spinner" aria-hidden="true" />
        <span>Loading…</span>
      </div>
    );
  }

  const r = route.data;
  const url = shortUrl(r);
  const blockedByAdmin = !!r.adminBlockedAt;
  const safetyBlocked = r.safetyBlocked ?? r.status === 'safety';
  const planSuspended = r.planSuspended ?? r.status === 'plan';
  const allowed = r.safety?.decision === 'allowed';

  return (
    <>
      <div>
        <Link to="/routes" className="back-link">
          <ArrowLeft size={14} aria-hidden="true" /> Routes
        </Link>
        <div className="detail-hero">
          <div className="page-header-main">
            <div className="detail-title-row">
              <h1 className="detail-title-mono">{url}</h1>
            </div>
            <div style={{ marginTop: '0.35rem' }}>
              <StatusBadge route={r} />
            </div>
          </div>

          <div className="actions">
            {!blockedByAdmin && (
              <button type="button" className="btn btn-danger" onClick={() => setDialog('block')}>
                <ShieldAlert size={15} aria-hidden="true" /> Block route
              </button>
            )}
            {safetyBlocked && r.safety?.waitingSince && !blockedByAdmin && (
              <button type="button" className="btn" onClick={() => setDialog('keep')}>
                Keep blocked
              </button>
            )}
            {safetyBlocked && (
              <button type="button" className="btn" onClick={() => setDialog('allow')}>
                <ShieldCheck size={15} aria-hidden="true" /> Allow route
              </button>
            )}
            {blockedByAdmin && !safetyBlocked && (
              <button type="button" className="btn" onClick={() => setDialog('unblock')}>
                <ShieldCheck size={15} aria-hidden="true" /> Unblock route
              </button>
            )}
          </div>
        </div>
      </div>

      {outcome && (
        <div className={outcome.ok ? 'alert alert-ok' : 'alert alert-warn'} role={outcome.ok ? 'status' : 'alert'}>
          {outcome.ok ? <CheckCircle2 size={16} aria-hidden="true" /> : <AlertCircle size={16} aria-hidden="true" />}
          <span>{outcome.text}</span>
        </div>
      )}

      {planSuspended && (
        <div className="alert alert-warn">
          <AlertTriangle size={16} aria-hidden="true" />
          <span>Suspended by the Owner's plan: that lifts only with the plan.</span>
        </div>
      )}

      <section className="panel" aria-labelledby="route-details-title">
        <div className="panel-header">
          <div className="panel-header-title">
            <Link2 size={16} className="panel-header-icon" aria-hidden="true" />
            <h2 id="route-details-title">Route details</h2>
          </div>
        </div>
        <div className="panel-body">
          <dl className="facts">
            <dt>Destination</dt>
            <dd className="mono">{r.dest ?? '—'}</dd>
            <dt>Workspace</dt>
            <dd>
              {r.workspaceId ? <Link to={`/workspaces/${r.workspaceId}`}>{r.workspace ?? r.workspaceId}</Link> : '—'}
            </dd>
            <dt>Domain</dt>
            <dd>{r.domainId ? <Link to={`/domains/${r.domainId}`}>{r.domain ?? r.domainId}</Link> : '—'}</dd>
            <dt>Owner</dt>
            <dd>
              {r.ownerId ? <Link to={`/users/${encodeURIComponent(r.ownerId)}`}>{r.ownerEmail ?? r.ownerId}</Link> : '—'}
            </dd>
            <dt>Created</dt>
            <dd>{new Date(r.createdAt).toLocaleString()}</dd>
            {safetyBlocked && (
              <>
                <dt>Safety check</dt>
                <dd>
                  <span className="badge badge-danger">{r.threat ?? 'Blocked'}</span>
                </dd>
              </>
            )}
            {(safetyBlocked || allowed) && (
              <>
                <dt>Flagged addresses</dt>
                <dd>
                  <Evidence safety={r.safety} />
                </dd>
              </>
            )}
            {r.safety?.decision && r.safety.decidedAt && (
              <>
                <dt>{allowed ? 'Allowed by administrator' : 'Kept blocked by administrator'}</dt>
                <dd>
                  {new Date(r.safety.decidedAt).toLocaleString()} by {r.safety.decidedByEmail ?? r.safety.decidedBy}:{' '}
                  {r.safety.decisionReason}
                </dd>
              </>
            )}
            {blockedByAdmin && (
              <>
                <dt>Blocked by administrator</dt>
                <dd>
                  {new Date(r.adminBlockedAt!).toLocaleString()} by {r.adminBlockedByEmail ?? r.adminBlockedBy}:{' '}
                  {r.adminBlockReason}
                </dd>
              </>
            )}
            {r.ownerBlocked && (
              <>
                <dt>Owner blocked</dt>
                <dd>
                  <span className="form-error">
                    The workspace's{' '}
                    {r.ownerId ? <Link to={`/users/${encodeURIComponent(r.ownerId)}`}>Owner</Link> : 'Owner'} is blocked, so
                    the route is served as blocked.
                  </span>
                </dd>
              </>
            )}
          </dl>
        </div>
      </section>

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
