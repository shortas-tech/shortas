import {
  ENTITLEMENT_KEYS,
  ENTITLEMENT_KINDS,
  EntitlementKey,
  EntitlementValue,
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

/** As the API resolves it: a grant, else the plan's value, else off or zero. */
function effective(key: EntitlementKey, plan: Plan, grants: Granted[]): EntitlementValue {
  const grant = grants.find((g) => g.key === key);
  const value = grant ? grant.value : plan.entitlements[key];
  if (value !== undefined) return value;
  return ENTITLEMENT_KINDS[key] === 'flag' ? false : 0;
}

/** The effective values that change if the user gets `plan` and `grants`. */
export function valueChanges(user: UserPlan, to: { plan?: Plan; grants?: Granted[] }): ValueChange[] {
  return ENTITLEMENT_KEYS.map((key) => ({
    key,
    before: effective(key, user.plan, user.grants),
    after: effective(key, to.plan ?? user.plan, to.grants ?? user.grants),
  })).filter((c) => c.before !== c.after);
}
