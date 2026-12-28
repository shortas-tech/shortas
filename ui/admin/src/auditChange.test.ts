import { describeChange } from './auditChange';
import { ACTION_LABELS } from './components/AuditHistory';
import { entry, PLANS } from './testUtils';

vi.mock('./config/auth', () => ({ currentUser: () => ({}), signOut: vi.fn(), token: async () => 'token' }));

const plan = { key: 'pro', name: 'Pro', is_default: false, entitlements: { routes: 50, mcp: false } };
const route = { adminBlocked: false, admin_block_reason: null, status: 'Active', status_reason: null };

const CASES: [string, unknown, unknown, string[]][] = [
  ['plan.create', null, { ...plan, price: { amount_cents: 900, currency: 'usd', interval: 'month' } },
    ['key pro', 'price 9.00 USD per month', 'routes 50', 'mcp off']],
  ['plan.update', plan, { ...plan, name: 'Pro+', entitlements: { routes: null, mcp: false, workspaces: null } },
    ['name: Pro to Pro+', 'routes: 50 to unlimited', 'workspaces: — to unlimited']],
  ['plan.delete', plan, null, ['key pro']],
  ['user.plan.set', { plan_id: 'p-free' }, { plan_id: 'p-pro' }, ['Free to Pro']],
  ['user.grant.set', { routes: 50 }, { routes: 500 }, ['routes: 50 to 500']],
  ['user.grant.delete', { routes: null }, null, ['routes: unlimited removed']],
  ['user.block', { blocked: false, blocked_reason: null }, { blocked: true, blocked_reason: 'spam' }, ['Block added']],
  ['user.unblock', { blocked: true, blocked_reason: 'spam' }, { blocked: false, blocked_reason: null },
    ['Block lifted, its reason was: spam']],
  ['route.block', route, { ...route, adminBlocked: true, admin_block_reason: 'abuse' }, ['Block added']],
  ['route.unblock', { adminBlocked: true, admin_block_reason: 'abuse', status: 'Blocked', status_reason: 'MALWARE' }, route,
    ['Block lifted, its reason was: abuse', 'Safety block lifted: malware']],
  ['route.keep_blocked', { ...route, status: 'Blocked', decision: null },
    { ...route, status: 'Blocked', decision: 'kept', decided_findings: [{ url: 'https://a', threat: 'MALWARE' }] },
    ['Safety block kept: https://a (malware)']],
  ['domain.verify', { state: 'pending', kept: 1 }, { state: 'verified', kept: 1 }, ['state: pending to verified']],
];

it.each(CASES)('describes %s', (action, before, after, lines) => {
  expect(describeChange(entry({ action, before, after }), PLANS)).toEqual(lines);
});

it('reads entries from before the API used snake_case', () => {
  const describe = (action: string, before: unknown, after: unknown) => describeChange(entry({ action, before, after }), PLANS);
  const price = (amountCents: number) => ({ amountCents, currency: 'usd', interval: 'month' });
  expect(describe('user.plan.set', { planId: 'p-free' }, { planId: 'p-pro' })).toEqual(['Free to Pro']);
  expect(describe('plan.update', { price: price(900) }, { price: price(1200) })).toEqual([
    'price: 9.00 USD per month to 12.00 USD per month',
  ]);
  expect(describe('user.unblock', { blocked: true, blockedReason: 'spam' }, { blocked: false, blockedReason: null })).toEqual([
    'Block lifted, its reason was: spam',
  ]);
  expect(describe('route.block', { adminBlocked: false }, { adminBlocked: true, adminBlockReason: 'abuse' })).toEqual(['Block added']);
  expect(
    describe('route.keep_blocked', {}, { decision: 'kept', decidedFindings: [{ url: 'https://a', threat: 'MALWARE' }] })
  ).toEqual(['Safety block kept: https://a (malware)']);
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
  const blocked = { blocked: true, blocked_reason: 'spam' };
  expect(describeChange(entry({ action: 'user.block', before: blocked, after: { ...blocked, blocked_reason: 'fraud' } }))).toEqual([
    'Block reason: spam to fraud',
  ]);
  expect(describeChange(entry({ action: 'user.block', before: blocked, after: blocked }))).toEqual([]);
  expect(describeChange(entry({ action: 'user.plan.set', before: { plan_id: 'x1' }, after: { plan_id: 'x2' } }))).toEqual(['x1 to x2']);
});

it('names what an approval covers, and when one ends', () => {
  const covered = [{ url: 'https://a', threat: 'MALWARE' }, { url: 'https://b', threat: 'UNWANTED_SOFTWARE' }];
  const blocked = { ...route, status: 'Blocked', status_reason: 'Safe Browsing: MALWARE', flagged: covered, decision: null, decided_findings: [] };
  const allowed = { ...route, flagged: covered, decision: 'allowed', decided_findings: covered };
  expect(describeChange(entry({ action: 'route.unblock', before: blocked, after: allowed }))).toEqual([
    'Safety block lifted: Safe Browsing: MALWARE',
    'Approved although flagged: https://a (malware)',
    'Approved although flagged: https://b (unwanted software)',
  ]);
  const stopped = { ...route, adminBlocked: true, admin_block_reason: 'abuse', decision: null, decided_findings: [] };
  expect(describeChange(entry({ action: 'route.block', before: { ...allowed, decided_findings: covered.slice(0, 1) }, after: stopped }))).toEqual([
    'Block added',
    'Approval ended: https://a (malware)',
  ]);
  expect(describeChange(entry({ action: 'route.keep_blocked', before: blocked, after: { ...blocked, decision: 'kept' } }))).toEqual([
    'Safety block kept, with no address flagged',
  ]);
});
