import { AuditEntry, ENTITLEMENT_KINDS, EntitlementKey, EntitlementValue, formatPrice, formatValue, Plan, PlanPrice } from './api';
import { threatName } from './threats';

type Fields = Record<string, unknown>;

const snakeCase = (name: string) => name.replace(/[A-Z]/g, (c) => `_${c.toLowerCase()}`);

/** An object's fields. Entries from before the API used snake_case name theirs in camelCase. */
const fields = (value: unknown): Fields =>
  value && typeof value === 'object' && !Array.isArray(value)
    ? Object.fromEntries(Object.entries(value).map(([name, v]) => [snakeCase(name), v]))
    : {};

const text = (value: unknown): string => {
  if (value === undefined || value === null) return 'none';
  return typeof value === 'object' ? JSON.stringify(value) : String(value);
};

const same = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

/** "field: a to b" for each top-level field that differs. */
const differences = (before: Fields, after: Fields): string[] =>
  Array.from(new Set([...Object.keys(before), ...Object.keys(after)]))
    .filter((key) => !same(before[key], after[key]))
    .map((key) => `${key}: ${text(before[key])} to ${text(after[key])}`);

const entitlement = (value: unknown) => formatValue(value as EntitlementValue | undefined);

function price(value: unknown): string {
  const parts = fields(value);
  return formatPrice(typeof parts.amount_cents === 'number' ? (parts as unknown as PlanPrice) : null);
}

function planFields(before: Fields, after: Fields): string[] {
  const { price: priceBefore, entitlements: valuesBefore, ...restBefore } = before;
  const { price: priceAfter, entitlements: valuesAfter, ...restAfter } = after;
  const [was, is] = [fields(valuesBefore), fields(valuesAfter)];
  return [
    ...differences(restBefore, restAfter),
    ...(same(priceBefore, priceAfter) ? [] : [`price: ${price(priceBefore)} to ${price(priceAfter)}`]),
    ...Array.from(new Set([...Object.keys(was), ...Object.keys(is)]))
      // Unlimited is null, so a missing value is not the same as null here.
      .filter((key) => key in was !== key in is || !same(was[key], is[key]))
      .map((key) => `${key}: ${entitlement(was[key])} to ${entitlement(is[key])}`),
  ];
}

const newPlan = (after: Fields): string[] => [
  ...(after.key ? [`key ${text(after.key)}`] : []),
  ...(after.price ? [`price ${price(after.price)}`] : []),
  ...Object.entries(fields(after.entitlements)).map(([key, value]) => `${key} ${entitlement(value)}`),
];

function setGrant(before: Fields, after: Fields): string[] {
  return Object.entries(after).map(([key, value]) => {
    if (!(key in before)) return `${key}: ${entitlement(value)} (not granted before)`;
    if (before[key] !== null) {
      return `${key}: ${entitlement(before[key])} to ${entitlement(value)}`;
    }
    // Older entries record a missing grant as null too, like an unlimited one; a feature's grant is never null.
    const was = ENTITLEMENT_KINDS[key as EntitlementKey] === 'flag' ? 'not granted before' : 'not granted, or unlimited, before';
    return `${key}: ${entitlement(value)} (${was})`;
  });
}

function blockChange(blocked: 'blocked' | 'admin_blocked', reason: string, before: Fields, after: Fields): string[] {
  if (!before[blocked] && after[blocked]) return ['Block added'];
  if (before[blocked] && !after[blocked]) return [`Block lifted, its reason was: ${text(before[reason])}`];
  if (!same(before[reason], after[reason])) return [`Block reason: ${text(before[reason])} to ${text(after[reason])}`];
  return [];
}

function routeBlock(before: Fields, after: Fields): string[] {
  const lines = blockChange('admin_blocked', 'admin_block_reason', before, after);
  if (before.status === 'Blocked' && after.status === 'Active') {
    lines.push(before.status_reason ? `Safety block lifted: ${threatName(text(before.status_reason))}` : 'Safety block lifted');
  }
  if (after.decision === 'allowed') lines.push(...findings(after.decided_findings).map((f) => `Approved although flagged: ${f}`));
  if (before.decision === 'allowed' && !after.decision) {
    lines.push(...findings(before.decided_findings).map((f) => `Approval ended: ${f}`));
  }
  return lines;
}

/** "address (threat)" for each finding. */
const findings = (value: unknown): string[] =>
  (Array.isArray(value) ? value : []).map(fields).map((f) => `${text(f.url)} (${threatName(text(f.threat))})`);

function keptBlock(after: Fields): string[] {
  const covered = findings(after.decided_findings);
  return covered.length > 0 ? covered.map((f) => `Safety block kept: ${f}`) : ['Safety block kept, with no address flagged'];
}

/** What an entry changed, in words; empty when nothing did. */
export function describeChange(entry: AuditEntry, plans: Plan[] = []): string[] {
  const [before, after] = [fields(entry.before), fields(entry.after)];
  const planName = (id: unknown) => plans.find((p) => p.id === id)?.name ?? text(id);
  switch (entry.action) {
    case 'plan.create':
      return newPlan(after);
    case 'plan.update':
      return planFields(before, after);
    case 'plan.delete':
      return before.key ? [`key ${text(before.key)}`] : [];
    case 'user.plan.set':
      return same(before.plan_id, after.plan_id) ? [] : [`${planName(before.plan_id)} to ${planName(after.plan_id)}`];
    case 'user.grant.set':
      return setGrant(before, after);
    case 'user.grant.delete':
      return Object.entries(before).map(([key, value]) => `${key}: ${entitlement(value)} removed`);
    case 'user.block':
    case 'user.unblock':
      return blockChange('blocked', 'blocked_reason', before, after);
    case 'route.block':
    case 'route.unblock':
      return routeBlock(before, after);
    case 'route.keep_blocked':
      return keptBlock(after);
    default:
      return differences(before, after);
  }
}
