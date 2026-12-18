import React from 'react';
import { api, AuditEntry } from '../api';
import { useLoad } from './useLoad';

export const ACTION_LABELS: Record<string, string> = {
  'plan.create': 'Created plan',
  'plan.update': 'Changed plan',
  'plan.delete': 'Deleted plan',
  'user.plan.set': 'Changed plan of user',
  'user.grant.set': 'Set grant',
  'user.grant.delete': 'Removed grant',
  'user.block': 'Blocked user',
  'user.unblock': 'Unblocked user',
  'route.block': 'Blocked route',
  'route.unblock': 'Unblocked route',
};

export const formatTime = (at: string) => new Date(at).toLocaleString();

/** `before` → `after`, compactly. */
export function change(entry: AuditEntry): string {
  const show = (v: unknown) => (v === undefined || v === null ? '—' : JSON.stringify(v));
  if (entry.before === undefined && entry.after === undefined) return '';
  return `${show(entry.before)} → ${show(entry.after)}`;
}

/** Administrators' changes to one user or route, newest first. */
const AuditHistory: React.FC<{ targetType: 'user' | 'route'; targetId: string; refreshKey?: number }> = ({
  targetType,
  targetId,
  refreshKey,
}) => {
  const { data, error, loading } = useLoad(() => api.audit({ targetType, targetId }), [targetType, targetId, refreshKey]);
  return (
    <section className="panel" aria-labelledby="history-title">
      <h2 id="history-title">History</h2>
      {loading && <p className="muted">Loading…</p>}
      {error && <p className="form-error">{error}</p>}
      {data && data.items.length === 0 && <p className="muted">No administrator has changed this yet.</p>}
      {data && data.items.length > 0 && (
        <ul className="history">
          {data.items.map((e) => (
            <li key={e.id}>
              <strong>{ACTION_LABELS[e.action] ?? e.action}</strong> by {e.actorEmail ?? e.actorId}, {formatTime(e.at)}
              {e.reason && <div>Reason: {e.reason}</div>}
              <div className="muted mono">{change(e)}</div>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
};

export default AuditHistory;
