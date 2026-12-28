import React from 'react';
import { useWorkspace } from '../../contexts/WorkspaceContext';
import { PlanPriceDto } from '../../services/api';
import { EntitlementKey, entitlementLabel, formatLimit, formatResetDate } from '../../utils/plans';
import LedgerSection from '../LedgerSection';
import PlanBilling from './PlanBilling';
import CheckoutReturn from './CheckoutReturn';
import PortalReturn from './PortalReturn';
import '../Settings.css';

const ROWS: { key: EntitlementKey; note?: string }[] = [
  { key: 'conversions' },
  { key: 'custom_domains', note: 'Shared domains do not count.' },
  { key: 'workspaces', note: 'Your personal workspace does not count.' },
  { key: 'workspace_members', note: 'Per workspace you own, pending invitations included.' },
  { key: 'routes', note: 'Across every workspace you own, your personal one included.' },
  { key: 'monthly_clicks', note: 'Links keep working past the limit; analytics pause until the count resets.' },
  { key: 'mcp', note: 'Manage links from Claude, Cursor and other AI assistants.' },
  { key: 'api', note: 'API keys for your own programs, in every workspace you own.' },
];

function formatCount(n: number): string {
  return n.toLocaleString('en-US');
}

function formatIncluded(value: Parameters<typeof formatLimit>[0]): string {
  return typeof value === 'number' ? formatCount(value) : formatLimit(value);
}

export function formatPrice(price?: PlanPriceDto | null): string {
  if (!price) return 'No charge';
  const amount = new Intl.NumberFormat('en-US', { style: 'currency', currency: price.currency }).format(price.amount_cents / 100);
  return `${amount} / ${price.interval}`;
}

/** The signed-in user's plan: what it allows, and what is in use. */
const PlanCard: React.FC = () => {
  const { plan, refreshEntitlements } = useWorkspace();

  return (
    <LedgerSection
      id="plan"
      title="Plan"
      summary={plan ? <><strong>{plan.plan.name}</strong> plan · {formatPrice(plan.plan.price)}</> : 'What your plan includes'}
    >
        <CheckoutReturn onConfirmed={refreshEntitlements} />
        <PortalReturn onSynced={refreshEntitlements} />
        {!plan ? (
          <p className="text-sm text-muted">Your plan could not be loaded.</p>
        ) : (
          <>
            <table className="ledger-table stacks plan-table" role="table">
              <thead>
                <tr role="row">
                  <th role="columnheader">Feature</th>
                  <th role="columnheader" className="num">Included</th>
                  <th role="columnheader" className="num">In use</th>
                </tr>
              </thead>
              <tbody>
                {ROWS.map(({ key, note }) => {
                  const usage = plan.usage[key];
                  return (
                    <tr key={key} role="row" data-entitlement={key}>
                      <td role="cell">
                        <div>
                        <div className="plan-feature">{entitlementLabel(key)}</div>
                        {note && <div className="plan-note">{note}</div>}
                        </div>
                      </td>
                      <td role="cell" className="num" data-label="Included">{formatIncluded(plan.entitlements.values[key])}</td>
                      <td role="cell" className="num" data-label="In use">
                        <div>
                        {usage ? formatCount(usage.used) : '—'}
                        {key === 'monthly_clicks' && plan.click_usage && (
                          <div className="plan-note">Resets {formatResetDate(plan.click_usage.resets_at)}</div>
                        )}
                        {!!usage?.suspended && (
                          <div><span className="status-label wait">{usage.suspended} suspended</span></div>
                        )}
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
            <div className="plan-footnotes">
              {Object.values(plan.usage).some((u) => u && u.suspended > 0) && (
                <p>
                  Suspended items are over your plan's limits. Upgrade to restore them, or swap one for an active one where it is listed.
                </p>
              )}
              <PlanBilling billing={plan.billing} planKey={plan.plan.key} onStale={refreshEntitlements} />
            </div>
          </>
        )}
    </LedgerSection>
  );
};

export default PlanCard;
