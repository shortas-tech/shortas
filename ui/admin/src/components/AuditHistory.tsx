import React from 'react';
import { AlertCircle, Clock } from 'lucide-react';
import { api, AuditEntry, Plan } from '../api';
import { describeChange } from '../auditChange';
import Pager from './Pager';
import { usePages } from './usePages';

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
  'route.keep_blocked': 'Kept route blocked',
};

export const formatTime = (at: string) => new Date(at).toLocaleString();

/** What an entry changed, one line per value; null when nothing did. */
export const ChangeLines: React.FC<{ entry: AuditEntry; plans?: Plan[] | null }> = ({ entry, plans }) => {
  const lines = describeChange(entry, plans ?? []);
  if (lines.length === 0) return null;
  return (
    <ul className="change-lines">
      {lines.map((line) => (
        <li key={line}>{line}</li>
      ))}
    </ul>
  );
};

const PAGE = 20;

interface Props {
  targetType: 'user' | 'route' | 'plan';
  targetId: string;
  refreshKey?: number;
  /** Names the plans in a user's plan changes. */
  plans?: Plan[] | null;
}

/** Administrators' changes to one user, route or plan, newest first. */
const AuditHistory: React.FC<Props> = ({ targetType, targetId, refreshKey, plans }) => {
  const { items, error, loading, pager } = usePages(
    (cursor) => api.audit({ targetType, targetId, limit: PAGE, cursor }),
    `${targetType} ${targetId} ${refreshKey}`
  );
  const onlyPage = !pager.first && !pager.previous && !pager.next;

  return (
    <section className="panel" aria-labelledby="history-title">
      <div className="panel-header">
        <div className="panel-header-title">
          <Clock size={16} className="panel-header-icon" aria-hidden="true" />
          <h2 id="history-title">History</h2>
        </div>
        {items && items.length > 0 && onlyPage && <span className="badge badge-neutral">{items.length}</span>}
      </div>

      <div className="panel-body">
        {loading && !items && (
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
        {items && items.length === 0 && <p className="muted small">No administrator has changed this yet.</p>}
        {items && items.length > 0 && (
          <ul className="history">
            {items.map((e) => (
              <li key={e.id}>
                <div className="history-head">
                  <span className="history-summary">
                    <strong>{ACTION_LABELS[e.action] ?? e.action}</strong> by {e.actorEmail ?? e.actorId}
                  </span>
                  <span className="history-time">{formatTime(e.at)}</span>
                </div>
                {e.reason && <div className="history-reason">Reason: {e.reason}</div>}
                <ChangeLines entry={e} plans={plans} />
              </li>
            ))}
          </ul>
        )}
        <Pager label="History" {...pager} />
      </div>
    </section>
  );
};

export default AuditHistory;
