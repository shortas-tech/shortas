import React from 'react';
import { AlertCircle, Clock } from 'lucide-react';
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
      <div className="panel-header">
        <div className="panel-header-title">
          <Clock size={16} className="panel-header-icon" aria-hidden="true" />
          <h2 id="history-title">History</h2>
        </div>
        {data && data.items.length > 0 && <span className="badge badge-neutral">{data.items.length}</span>}
      </div>

      <div className="panel-body">
        {loading && !data && (
          <div className="loading-state" style={{ padding: '0.5rem 0' }}>
            <span className="spinner" aria-hidden="true" />
            <span>Loading…</span>
          </div>
        )}
        {error && (
          <div className="alert alert-error" role="alert">
            <AlertCircle size={16} aria-hidden="true" />
            <span>{error}</span>
          </div>
        )}
        {data && data.items.length === 0 && <p className="muted small">No administrator has changed this yet.</p>}
        {data && data.items.length > 0 && (
          <ul className="history">
            {data.items.map((e) => {
              const diff = change(e);
              return (
                <li key={e.id}>
                  <div className="history-head">
                    <span className="history-summary">
                      <strong>{ACTION_LABELS[e.action] ?? e.action}</strong> by {e.actorEmail ?? e.actorId}
                    </span>
                    <span className="history-time">{formatTime(e.at)}</span>
                  </div>
                  {e.reason && <div className="history-reason">Reason: {e.reason}</div>}
                  {diff && <div className="diff-chip">{diff}</div>}
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </section>
  );
};

export default AuditHistory;
