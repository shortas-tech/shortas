import {
  ENTITLEMENT_KEYS,
  ENTITLEMENT_KINDS,
  EntitlementKey,
  EntitlementValue,
  EntitlementValues,
  Grant,
  Plan,
  UserPlan,
} from './api';

export interface ValueChange {
  key: EntitlementKey;
  before: EntitlementValue;
  after: EntitlementValue;
}

type Granted = Pick<Grant, 'key' | 'value'>;

/** A plan's value: a missing one is off or zero. */
export function planValue(key: EntitlementKey, values: EntitlementValues): EntitlementValue {
  const value = values[key];
  if (value !== undefined) return value;
  return ENTITLEMENT_KINDS[key] === 'flag' ? false : 0;
}

/** As the API resolves it: a grant, else the plan's value. */
function effective(key: EntitlementKey, plan: Plan, grants: Granted[]): EntitlementValue {
  const grant = grants.find((g) => g.key === key);
  return grant ? grant.value : planValue(key, plan.entitlements);
}

/** The values that differ between two versions of a plan. */
export function planChanges(before: EntitlementValues, after: EntitlementValues): ValueChange[] {
  return ENTITLEMENT_KEYS.map((key) => ({
    key,
    before: planValue(key, before),
    after: planValue(key, after),
  })).filter((c) => c.before !== c.after);
}

/** The effective values that change if the user gets `plan` and `grants`. */
export function valueChanges(user: UserPlan, to: { plan?: Plan; grants?: Granted[] }): ValueChange[] {
  return ENTITLEMENT_KEYS.map((key) => ({
    key,
    before: effective(key, user.plan, user.grants),
    after: effective(key, to.plan ?? user.plan, to.grants ?? user.grants),
  })).filter((c) => c.before !== c.after);
}
