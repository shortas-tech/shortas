import React, { useState } from 'react';
import { Link, useParams } from 'react-router-dom';
import { api, shortUrl } from '../api';
import { useLoad } from '../components/useLoad';
import ReasonDialog from '../components/ReasonDialog';
import AuditHistory from '../components/AuditHistory';
import { StatusBadge } from './Routes';

/** One route: how it is served, its blocks and history. */
const RouteDetail: React.FC = () => {
  const { routeId = '' } = useParams();
  const [round, setRound] = useState(0);
  const route = useLoad(() => api.route(routeId), [routeId, round]);
  const [dialog, setDialog] = useState<'block' | 'unblock' | null>(null);
  const [ok, setOk] = useState<string | null>(null);

  if (route.error) return <p className="form-error">{route.error}</p>;
  if (!route.data) return <p className="muted">Loading…</p>;
  const r = route.data;
  const url = shortUrl(r);
  const blockedByAdmin = !!r.adminBlockedAt;
  const unblockable = blockedByAdmin || r.status === 'safety';

  return (
    <>
      <p>
        <Link to="/routes">← Routes</Link>
      </p>
      <h1>{url}</h1>
      <p>
        <StatusBadge route={r} />
      </p>
      {ok && (
        <p className="form-ok" role="status">
          {ok}
        </p>
      )}
      <dl className="facts">
        <dt>Destination</dt>
        <dd className="mono">{r.dest ?? '—'}</dd>
        <dt>Workspace</dt>
        <dd>{r.workspace ?? '—'}</dd>
        <dt>Owner</dt>
        <dd>{r.ownerId ? <Link to={`/users/${encodeURIComponent(r.ownerId)}`}>{r.ownerEmail ?? r.ownerId}</Link> : '—'}</dd>
        <dt>Created</dt>
        <dd>{new Date(r.createdAt).toLocaleString()}</dd>
        {r.threat && (
          <>
            <dt>Safety check</dt>
            <dd>{r.threat}</dd>
          </>
        )}
        {blockedByAdmin && (
          <>
            <dt>Blocked by administrator</dt>
            <dd>
              {new Date(r.adminBlockedAt!).toLocaleString()} by {r.adminBlockedByEmail ?? r.adminBlockedBy}: {r.adminBlockReason}
            </dd>
          </>
        )}
        {r.ownerBlocked && (
          <>
            <dt>Owner</dt>
            <dd>The workspace's Owner is blocked, so the route is served as blocked.</dd>
          </>
        )}
      </dl>

      <div className="actions">
        {!blockedByAdmin && (
          <button type="button" className="btn btn-danger" onClick={() => setDialog('block')}>
            Block route
          </button>
        )}
        {unblockable && (
          <button type="button" className="btn" onClick={() => setDialog('unblock')}>
            Unblock route
          </button>
        )}
      </div>
      {r.status === 'plan' && <p className="muted small">Suspended by the Owner's plan: that lifts only with the plan.</p>}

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
          consequence="Lifts the administrator's block and any safety block. A plan suspension stays, and the next daily safety check blocks the route again if it is still unsafe."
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
