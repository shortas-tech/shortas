import React from 'react';
import { api, AuditEntry, Plan } from '../api';
import { describeChange } from '../auditChange';
import LedgerSection from './LedgerSection';
import Pager from './Pager';
import { LoadState } from './States';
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
    (cursor) => api.audit({ target_type: targetType, target_id: targetId, limit: PAGE, cursor }),
    `${targetType} ${targetId} ${refreshKey}`
  );
  const onlyPage = !pager.first && !pager.previous && !pager.next;

  return (
    <LedgerSection id="history-title" title="History" summary={items && items.length > 0 && onlyPage ? items.length : undefined}>
      <LoadState error={error} loading={loading && !items} />
      {items && items.length === 0 && <p className="ledger-empty">No administrator has changed this yet.</p>}
      {items && items.length > 0 && (
        <ul className="ledger-rows">
          {items.map((e) => (
            <li key={e.id} className="history-row">
              <span>
                <strong>{ACTION_LABELS[e.action] ?? e.action}</strong> by {e.actor_email ?? e.actor_id}
              </span>
              <div>
                {e.reason && <p>Reason: {e.reason}</p>}
                <ChangeLines entry={e} plans={plans} />
              </div>
              <span className="history-time">{formatTime(e.at)}</span>
            </li>
          ))}
        </ul>
      )}
      <Pager label="History" {...pager} />
    </LedgerSection>
  );
};

export default AuditHistory;
