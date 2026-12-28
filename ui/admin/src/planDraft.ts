import {
  EntitlementKey,
  EntitlementValues,
  ENTITLEMENT_KEYS,
  ENTITLEMENT_KINDS,
  parseGrant,
  Plan,
  PlanInput,
  PlanPrice,
} from './api';
import { planValue } from './entitlements';

/** A plan as typed into the form. */
export interface PlanDraft {
  key: string;
  name: string;
  /** Empty for a plan without a price. */
  amount: string;
  currency: string;
  interval: PlanPrice['interval'];
  flags: Partial<Record<EntitlementKey, boolean>>;
  limits: Partial<Record<EntitlementKey, { count: string; unlimited: boolean }>>;
}

/** The form for `plan`, or for a new one. */
export function toDraft(plan?: Plan): PlanDraft {
  const draft: PlanDraft = {
    key: plan?.key ?? '',
    name: plan?.name ?? '',
    amount: plan?.price ? (plan.price.amount_cents / 100).toFixed(2) : '',
    currency: plan?.price?.currency ?? 'EUR',
    interval: plan?.price?.interval ?? 'month',
    flags: {},
    limits: {},
  };
  for (const key of ENTITLEMENT_KEYS) {
    const value = planValue(key, plan?.entitlements ?? {});
    if (typeof value === 'boolean') draft.flags[key] = value;
    else draft.limits[key] = { count: value === null ? '' : String(value), unlimited: value === null };
  }
  return draft;
}

function price({ amount, currency, interval }: PlanDraft): PlanPrice | null {
  const typed = amount.trim();
  if (!typed) return null;
  // From the digits, as 19.99 * 100 is not a whole number.
  const [, whole, cents = ''] = /^(\d{1,9})(?:[.,](\d{1,2}))?$/.exec(typed) ?? [];
  if (whole === undefined) throw new Error('Enter the price as an amount such as 9 or 9.50, or leave it empty.');
  if (!/^[a-z]{3}$/i.test(currency.trim())) throw new Error('Enter the currency as a three-letter code such as EUR.');
  return {
    amount_cents: Number(whole) * 100 + Number(cents.padEnd(2, '0')),
    currency: currency.trim().toUpperCase(),
    interval,
  };
}

/** The plan to send, checked as the API checks it. Throws a message saying what is wrong. */
export function fromDraft(draft: PlanDraft): Omit<PlanInput, 'is_default'> {
  const key = draft.key.trim();
  if (!/^[a-z0-9_-]{1,50}$/.test(key)) throw new Error("Enter a key of 1 to 50 characters: a-z, 0-9, '-' or '_'.");
  const name = draft.name.trim();
  if (!name || name.length > 100) throw new Error('Enter a name of 1 to 100 characters.');
  const entitlements: EntitlementValues = {};
  for (const k of ENTITLEMENT_KEYS) {
    if (ENTITLEMENT_KINDS[k] === 'flag') {
      entitlements[k] = draft.flags[k] ?? false;
    } else {
      const limit = draft.limits[k];
      entitlements[k] = limit?.unlimited ? null : parseGrant(k, limit?.count ?? '');
    }
  }
  return { key, name, price: price(draft), entitlements };
}
