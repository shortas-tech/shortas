import { describeChange } from './auditChange';
import { ACTION_LABELS } from './components/AuditHistory';
import { entry, PLANS } from './testUtils';

jest.mock('./config/keycloak', () => ({ currentUser: () => ({}), signOut: jest.fn(), token: async () => 'token' }));

const plan = { key: 'pro', name: 'Pro', isDefault: false, entitlements: { routes: 50, mcp: false } };
const route = { adminBlocked: false, adminBlockReason: null, status: 'Active', statusReason: null };

const CASES: [string, unknown, unknown, string[]][] = [
  ['plan.create', null, { ...plan, price: { amountCents: 900, currency: 'usd', interval: 'month' } },
    ['key pro', 'price 9.00 USD per month', 'routes 50', 'mcp off']],
  ['plan.update', plan, { ...plan, name: 'Pro+', entitlements: { routes: null, mcp: false, workspaces: null } },
    ['name: Pro to Pro+', 'routes: 50 to unlimited', 'workspaces: — to unlimited']],
  ['plan.delete', plan, null, ['key pro']],
  ['user.plan.set', { planId: 'p-free' }, { planId: 'p-pro' }, ['Free to Pro']],
  ['user.grant.set', { routes: 50 }, { routes: 500 }, ['routes: 50 to 500']],
  ['user.grant.delete', { routes: null }, null, ['routes: unlimited removed']],
  ['user.block', { blocked: false, blockedReason: null }, { blocked: true, blockedReason: 'spam' }, ['Block added']],
  ['user.unblock', { blocked: true, blockedReason: 'spam' }, { blocked: false, blockedReason: null },
    ['Block lifted, its reason was: spam']],
  ['route.block', route, { ...route, adminBlocked: true, adminBlockReason: 'abuse' }, ['Block added']],
  ['route.unblock', { adminBlocked: true, adminBlockReason: 'abuse', status: 'Blocked', statusReason: 'MALWARE' }, route,
    ['Block lifted, its reason was: abuse', 'Safety block lifted: MALWARE']],
  ['domain.verify', { state: 'pending', kept: 1 }, { state: 'verified', kept: 1 }, ['state: pending to verified']],
];

it.each(CASES)('describes %s', (action, before, after, lines) => {
  expect(describeChange(entry({ action, before, after }), PLANS)).toEqual(lines);
});

it('covers every known action', () => {
  const covered = CASES.map(([action]) => action);
  expect(Object.keys(ACTION_LABELS).filter((a) => !covered.includes(a))).toEqual([]);
});

it('tells a first grant, and does not guess for older entries', () => {
  const set = (before: unknown, after: unknown) => describeChange(entry({ action: 'user.grant.set', before, after }));
  expect(set({}, { routes: 500 })).toEqual(['routes: 500 (not granted before)']);
  expect(set({ routes: null }, { routes: 500 })).toEqual(['routes: 500 (not granted, or unlimited, before)']);
  expect(set({ mcp: null }, { mcp: true })).toEqual(['mcp: on (not granted before)']);
});

it('describes a changed block reason, and nothing when nothing changed', () => {
  const blocked = { blocked: true, blockedReason: 'spam' };
  expect(describeChange(entry({ action: 'user.block', before: blocked, after: { ...blocked, blockedReason: 'fraud' } }))).toEqual([
    'Block reason: spam to fraud',
  ]);
  expect(describeChange(entry({ action: 'user.block', before: blocked, after: blocked }))).toEqual([]);
  expect(describeChange(entry({ action: 'user.plan.set', before: { planId: 'x1' }, after: { planId: 'x2' } }))).toEqual(['x1 to x2']);
});
