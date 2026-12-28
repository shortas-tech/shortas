import React, { useState } from 'react';
import { apiService, BillingDto } from '../../services/api';

/** "January 31, 2027". */
export function formatBillingDate(iso: string | null | undefined): string {
  if (!iso) return '';
  return new Date(iso).toLocaleDateString('en-US', { year: 'numeric', month: 'long', day: 'numeric', timeZone: 'UTC' });
}

/** "pro" -> "Pro". */
export function planLabel(key: string): string {
  return key.charAt(0).toUpperCase() + key.slice(1);
}

/**
 * The plans to offer as upgrades. `purchasable` starts with the cheapest, so
 * these are the ones after the user's own; all of them on a plan that cannot
 * be bought, such as Free.
 */
export function upgradesFrom(purchasable: string[], planKey: string): string[] {
  return purchasable.slice(purchasable.indexOf(planKey) + 1);
}

function errorMessage(err: any, fallback: string): string {
  return err?.response?.data?.message || fallback;
}

interface Props {
  billing?: BillingDto;
  /** The key of the user's current plan. */
  planKey: string;
  /** Reload the plan, e.g. after a checkout was refused as already subscribed. */
  onStale?: () => void;
}

/**
 * Upgrade, renewal and payment state of the user's own plan. Renders nothing
 * where billing is not set up: plans are then changed by an administrator.
 */
const PlanBilling: React.FC<Props> = ({ billing, planKey, onStale }) => {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!billing?.enabled) {
    return <p>Plan changes are made by an administrator for now.</p>;
  }

  const go = async (action: () => Promise<string>, fallback: string) => {
    setBusy(true);
    setError(null);
    try {
      window.location.assign(await action());
    } catch (err: any) {
      if (err?.response?.status === 409) onStale?.();
      setError(errorMessage(err, fallback));
      setBusy(false);
    }
  };
  const checkout = (key: string) => go(() => apiService.billing.checkout(key), 'Checkout could not be started. Please try again.');
  const portal = () => go(() => apiService.billing.portal(), 'The billing portal could not be opened. Please try again.');

  const sub = billing.subscription;
  const active = sub?.gives_access ? sub : null;
  const upgrades = active?.status === 'past_due' ? [] : upgradesFrom(billing.purchasable, active?.plan_key ?? planKey);
  const planName = active?.plan_key ? planLabel(active.plan_key) : null;
  const subscribedTo = planName ?? 'Your subscription';

  return (
    <div className="plan-billing" data-testid="plan-billing">
      {active?.status === 'past_due' && (
        <div className="alert alert-warning" role="alert">
          Your last payment failed. Update your payment method to keep {planName ?? 'your plan'}.
        </div>
      )}
      {active && active.status !== 'past_due' && (
        <p data-testid="plan-renewal">
          {active.cancel_at_period_end
            ? <>{subscribedTo} ends on <strong>{formatBillingDate(active.current_period_end)}</strong>. You keep it until then.</>
            : <>{subscribedTo} renews on <strong>{formatBillingDate(active.current_period_end)}</strong>.</>}
        </p>
      )}
      {error && <div className="alert alert-error" role="alert">{error}</div>}
      <div className="plan-billing-actions">
        {upgrades.map((key) => (
          // A subscriber changes plan in Polar's portal, which shows the price and
          // asks to confirm. A checkout would start a second subscription.
          <button key={key} type="button" className="btn btn-primary" disabled={busy} onClick={() => (active ? portal() : checkout(key))}>
            Upgrade to {planLabel(key)}
          </button>
        ))}
        {sub && (
          <button type="button" className={`btn ${active?.status === 'past_due' ? 'btn-primary' : 'btn-outline'}`} disabled={busy} onClick={portal}>
            {active?.status === 'past_due' ? 'Update payment method' : 'Manage billing'}
          </button>
        )}
      </div>
      <p className="plan-note">Payments are handled by Polar, our merchant of record.</p>
    </div>
  );
};

export default PlanBilling;
