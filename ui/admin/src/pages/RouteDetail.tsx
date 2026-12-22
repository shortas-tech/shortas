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
import { AdminRoute, api, shortUrl } from '../api';
import { useLoad } from '../components/useLoad';
import ReasonDialog from '../components/ReasonDialog';
import AuditHistory from '../components/AuditHistory';
import { StatusBadge } from './Routes';

/** What unblocking lifts, and what still stops the route after it. */
function unblockConsequence(r: AdminRoute, safety: boolean, plan: boolean): string {
  const lifted = [r.adminBlockedAt && "the administrator's block", safety && 'the safety block'].filter(Boolean);
  const rest = [
    r.ownerBlocked && 'The route stays stopped until its Owner is unblocked.',
    plan && 'The route stays suspended by plan.',
  ].filter(Boolean);
  return [
    `Lifts ${lifted.join(' and ')}.`,
    ...(rest.length > 0 ? rest : ['The route redirects again within a minute.']),
    ...(safety ? ['The next daily safety check blocks it again if it is still unsafe.'] : []),
  ].join(' ');
}

/** One route: how it is served, its blocks and history. */
const RouteDetail: React.FC = () => {
  const { routeId = '' } = useParams();
  const [round, setRound] = useState(0);
  const route = useLoad(() => api.route(routeId), [routeId, round]);
  const [dialog, setDialog] = useState<'block' | 'unblock' | null>(null);
  const [ok, setOk] = useState<string | null>(null);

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
  const unblockable = blockedByAdmin || safetyBlocked;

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
            {unblockable && (
              <button type="button" className="btn" onClick={() => setDialog('unblock')}>
                <ShieldCheck size={15} aria-hidden="true" /> Unblock route
              </button>
            )}
          </div>
        </div>
      </div>

      {ok && (
        <div className="alert alert-ok" role="status">
          <CheckCircle2 size={16} aria-hidden="true" />
          <span>{ok}</span>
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
            <dd>{r.workspace ?? '—'}</dd>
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
            setOk('Route blocked');
            setRound((n) => n + 1);
          }}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog === 'unblock' && (
        <ReasonDialog
          title={`Unblock ${url}`}
          consequence={unblockConsequence(r, safetyBlocked, planSuspended)}
          action="Unblock route"
          onConfirm={async (reason) => {
            await api.unblockRoute(r.id, reason);
            setOk('Route unblocked');
            setRound((n) => n + 1);
          }}
          onClose={() => setDialog(null)}
        />
      )}
    </>
  );
};

export default RouteDetail;
