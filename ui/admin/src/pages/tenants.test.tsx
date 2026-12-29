import type { Mocked } from 'vitest';
import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { api } from '../api';
import { domain, overview, page, PLANS, renderAt, route, SHARED, userDetail, userPlan, workspace } from '../testUtils';

vi.mock('../config/auth', () => ({
  currentUser: () => ({ id: 'admin-1', email: 'alice@shortas.com' }),
  signOut: vi.fn(),
  token: async () => 'token',
}));

vi.mock('../api', async () => {
  const actual = await vi.importActual<typeof import('../api')>('../api');
  const fns = [
    'domains', 'domain', 'workspaces', 'workspace', 'members', 'invitations',
    'overview', 'user', 'userPlan', 'plans', 'routes', 'route', 'audit',
  ];
  return { ...actual, api: Object.fromEntries(fns.map((f) => [f, vi.fn()])) };
});

const mocked = api as Mocked<typeof api>;
const member = { user_id: 'u1', email: 'owner@acme.com', role: 'Owner', joined_at: '2026-12-01T00:00:00Z', plan_suspended: false };

beforeEach(() => {
  vi.clearAllMocks();
  mocked.domains.mockResolvedValue(page([domain()]));
  mocked.domain.mockResolvedValue(domain());
  mocked.workspaces.mockResolvedValue(page([workspace()]));
  mocked.workspace.mockResolvedValue(workspace());
  mocked.members.mockResolvedValue(page([member]));
  mocked.invitations.mockResolvedValue(page([]));
  mocked.overview.mockResolvedValue(overview());
  mocked.user.mockResolvedValue(userDetail());
  mocked.userPlan.mockResolvedValue(userPlan());
  mocked.plans.mockResolvedValue(PLANS);
  mocked.routes.mockResolvedValue(page([route()]));
  mocked.route.mockResolvedValue(route());
  mocked.audit.mockResolvedValue(page([]));
});

const pick = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }));
const row = (name: string) => screen.getByText(name).closest('tr') as HTMLElement;
/** What the domain page says about `term`. */
const fact = (term: string) => screen.getByText(term, { selector: 'dt' }).nextElementSibling as HTMLElement;
const openDomain = async (over: Parameters<typeof domain>[0] = {}) => {
  mocked.domain.mockResolvedValue(domain(over));
  renderAt('/domains/d1');
  await screen.findByRole('heading', { name: 'go.acme.com' });
};

describe('Domains', () => {
  it('lists domains with their DNS status, suspension and owner', async () => {
    mocked.domains.mockResolvedValue(
      page([
        domain({ dns_status: 'failed', dns_reason: 'txt_record_missing', plan_suspended: true, owner_blocked: true }),
        SHARED,
      ])
    );
    renderAt('/domains');
    expect(await screen.findByText('go.acme.com')).toHaveAttribute('href', '/domains/d1');
    const own = within(row('go.acme.com'));
    expect(own.getByText('DNS check failed')).toBeInTheDocument();
    expect(own.getByText('TXT record not found')).toBeInTheDocument();
    expect(own.getByText('Suspended by plan')).toBeInTheDocument();
    expect(own.getByText('owner@acme.com')).toHaveAttribute('href', '/users/u1');
    expect(own.getByText('blocked')).toBeInTheDocument();
    const shared = within(row('shortas.space'));
    expect(shared.getByText('Shared, DNS not checked')).toBeInTheDocument();
    expect(shared.queryByText('DNS verified')).not.toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Domains' })).toHaveAttribute('href', '/domains');
  });

  it('filters, searches and pages, starting over with each filter', async () => {
    mocked.domains.mockResolvedValue(page([domain()], 'next'));
    renderAt('/domains?owner=u1');
    await screen.findByText('go.acme.com');
    expect(screen.getByText('Owned by', { exact: false })).toBeInTheDocument();
    click('Next');
    await waitFor(() => expect(mocked.domains).toHaveBeenLastCalledWith(expect.objectContaining({ cursor: 'next', owner_id: 'u1' })));
    pick('DNS status', 'failed');
    await waitFor(() => expect(mocked.domains).toHaveBeenLastCalledWith(expect.objectContaining({ status: 'failed', cursor: '' })));
    pick('Plan suspension', 'true');
    pick('Search by domain or owner email', ' acme ');
    click('Search');
    await waitFor(() =>
      expect(mocked.domains).toHaveBeenLastCalledWith({ q: 'acme', status: 'failed', suspended: 'true', owner_id: 'u1', cursor: '' })
    );
    click('Clear');
    click('Show every owner');
    await waitFor(() =>
      expect(mocked.domains).toHaveBeenLastCalledWith({ q: '', status: '', suspended: '', owner_id: '', cursor: '' })
    );
  });

  it('says when nothing matches and when loading fails', async () => {
    mocked.domains.mockResolvedValueOnce(page([]));
    const { unmount } = renderAt('/domains');
    expect(await screen.findByText('No domains match.')).toBeInTheDocument();
    unmount();
    mocked.domains.mockRejectedValueOnce(new Error('down'));
    renderAt('/domains');
    expect(await screen.findByRole('alert')).toHaveTextContent('down');
  });
});

describe('Domain', () => {
  it('shows each part and the records it needs', async () => {
    await openDomain();
    expect(fact('DNS')).toHaveTextContent('DNS verified');
    expect(fact('DNS')).toHaveTextContent('Next check: In 4 minutes');
    expect(fact('DNS')).not.toHaveTextContent('may still redirect');
    expect(fact('Certificate')).toHaveTextContent(`Valid until ${new Date('2027-03-01T12:00:00Z').toLocaleDateString()}`);
    expect(fact('Plan')).toHaveTextContent('Not suspended');
    expect(within(fact('Owner')).getByRole('link')).toHaveAttribute('href', '/users/u1');
    expect(fact('TXT name')).toHaveTextContent('_shortas-domain-challenge.go.acme.com');
    expect(fact('TXT value')).toHaveTextContent('shortas-verify=0123');
    expect(fact('CNAME, recommended')).toHaveTextContent('links.example.net');
    expect(fact('A, one of')).toHaveTextContent('203.0.113.7, 203.0.113.8');
    expect(screen.queryByText('AAAA, if any, one of')).not.toBeInTheDocument();
    expect(screen.getByText('12 routes')).toHaveAttribute('href', '/routes?domain=go.acme.com');
    expect(within(screen.getByRole('main')).queryByRole('button')).not.toBeInTheDocument();
  });

  // Every reason of domain-verifier's `VerificationReason` for a failure.
  it.each([
    ['txt_record_missing', 'TXT record not found'],
    ['txt_record_mismatch', 'TXT record value incorrect'],
    ['a_record_missing', "Domain doesn't point to our servers yet"],
    ['a_record_invalid', 'Domain points to another address'],
    ['aaaa_record_invalid', 'AAAA record points to wrong IP'],
    ['dns_timeout', 'DNS lookup timed out'],
    ['dns_error: SERVFAIL', 'DNS error: SERVFAIL'],
    ['dns_error', 'DNS error'],
    ['something_new', 'something_new'],
  ])('words the reason %s', async (reason, words) => {
    await openDomain({ dns_status: 'failed', dns_reason: reason });
    expect(within(fact('DNS')).getByText(words)).toBeInTheDocument();
    expect(fact('DNS')).toHaveTextContent('Links may still redirect');
  });

  it.each([
    ['not_checked', 'pending' as const, 'Verification pending'],
    ['txt_record_valid', 'verified' as const, 'TXT record verified'],
    ['a_record_valid', 'verified' as const, 'A record verified'],
  ])('words %s, which is no failure', async (reason, status, words) => {
    await openDomain({ dns_status: status, dns_reason: reason });
    expect(within(fact('DNS')).getByText(words)).toBeInTheDocument();
  });

  it.each([
    [-60 * 60_000, 'Next check: Overdue since'],
    [-60_000, 'Next check: Due now'],
    [30_000, 'Next check: In 1 minute'],
    [null, 'Next check: Unknown'],
  ])('shows a next check %s ms away', async (ms, words) => {
    await openDomain({ next_check_at: ms === null ? null : new Date(Date.now() + ms).toISOString() });
    expect(fact('DNS')).toHaveTextContent(words);
  });

  it.each([
    ['expired' as const, '2026-01-02T12:00:00Z', 'Expired on', true],
    ['none' as const, null, 'No certificate in the router', true],
    ['unknown' as const, null, "The router's API did not answer", false],
  ])('shows a certificate that is %s', async (state, expiresAt, words, warns) => {
    await openDomain({ certificate: { state, expires_at: expiresAt } });
    expect(fact('Certificate')).toHaveTextContent(words);
    expect(/browser warning/.test(fact('Certificate').textContent ?? '')).toBe(warns);
    expect(fact('DNS')).toHaveTextContent('DNS verified');
  });

  it('shows a suspension and a blocked owner beside correct DNS', async () => {
    await openDomain({ plan_suspended: true, owner_blocked: true });
    expect(fact('DNS')).toHaveTextContent('DNS verified');
    expect(fact('Plan')).toHaveTextContent('Suspended by plan');
    expect(fact('Owner')).toHaveTextContent('blocked');
    expect(fact('Owner')).toHaveTextContent('Links in workspaces they own');
  });

  it('says when the records cannot be read', async () => {
    await openDomain({ records: null });
    expect(screen.getByText(/The records can't be shown now/)).toBeInTheDocument();
    expect(fact('DNS')).toHaveTextContent('DNS verified');
  });

  it('shows a shared domain without records, owner or warning', async () => {
    mocked.domain.mockResolvedValue({ ...SHARED, certificate: { state: 'none' } });
    renderAt('/domains/d-shared');
    await screen.findByRole('heading', { name: 'shortas.space' });
    expect(fact('DNS')).toHaveTextContent('Shared, DNS not checked');
    expect(fact('Owner')).toHaveTextContent('None: a shared domain');
    expect(fact('Certificate')).not.toHaveTextContent('browser warning');
    expect(screen.queryByText('DNS records it needs')).not.toBeInTheDocument();
  });

  it('says when there is no such domain', async () => {
    mocked.domain.mockRejectedValue({ response: { data: { message: 'Domain not found: d9' } } });
    renderAt('/domains/d9');
    expect(await screen.findByRole('alert')).toHaveTextContent('Domain not found');
  });
});

describe('Workspaces', () => {
  it('lists workspaces, also without an owner', async () => {
    mocked.workspaces.mockResolvedValue(
      page([workspace({ plan_suspended: true }), workspace({ id: 'w2', name: 'Orphan', owner_id: null, owner_email: null })])
    );
    renderAt('/workspaces');
    expect(await screen.findByText('Marketing')).toHaveAttribute('href', '/workspaces/w1');
    expect(within(row('Marketing')).getByText('Suspended by plan')).toBeInTheDocument();
    expect(within(row('Marketing')).getByText('owner@acme.com')).toHaveAttribute('href', '/users/u1');
    expect(within(row('Orphan')).getByText('No owner')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Workspaces' })).toHaveAttribute('href', '/workspaces');
  });

  it('filters, searches and pages', async () => {
    mocked.workspaces.mockResolvedValue(page([workspace()], 'next'));
    renderAt('/workspaces');
    await screen.findByText('Marketing');
    click('Next');
    await waitFor(() => expect(mocked.workspaces).toHaveBeenLastCalledWith(expect.objectContaining({ cursor: 'next' })));
    pick('Plan suspension', 'false');
    pick('Search by workspace or owner email', 'mark');
    click('Search');
    await waitFor(() =>
      expect(mocked.workspaces).toHaveBeenLastCalledWith({ q: 'mark', suspended: 'false', owner_id: '', cursor: '' })
    );
  });
});

describe('Workspace', () => {
  it('shows members, one suspended, and pages them apart from the invitations', async () => {
    mocked.members.mockResolvedValue(
      page([member, { ...member, user_id: 'u2', email: 'bo@acme.com', role: 'Member', plan_suspended: true }, { ...member, user_id: 'gone', email: null }], 'more')
    );
    mocked.invitations.mockResolvedValue(
      page([{ id: 'i1', email: 'ana@example.com', role: 'Member', invited_by: 'u1', invited_by_email: 'owner@acme.com', created_at: '2026-12-20T00:00:00Z', expires_at: '2026-12-27T00:00:00Z' }])
    );
    renderAt('/workspaces/w1');
    expect(await screen.findByText('bo@acme.com')).toHaveAttribute('href', '/users/u2');
    expect(within(row('bo@acme.com')).getByText('Suspended by plan')).toBeInTheDocument();
    expect(screen.getByText('gone (no longer a user)')).toBeInTheDocument();
    expect(await screen.findByText('ana@example.com')).toBeInTheDocument();
    expect(within(row('ana@example.com')).queryByRole('link')).not.toBeInTheDocument();
    expect(screen.getByText('40 routes')).toHaveAttribute('href', '/routes?workspace=w1');
    click('Next');
    await waitFor(() => expect(mocked.members).toHaveBeenLastCalledWith('w1', { limit: 20, cursor: 'more' }));
    expect(mocked.invitations).toHaveBeenCalledTimes(1);
  });

  it('says when there are no invitations', async () => {
    renderAt('/workspaces/w1');
    const section = (await screen.findByText('Pending invitations')).closest('section') as HTMLElement;
    expect(await within(section).findByText('None.')).toBeInTheDocument();
  });
});

describe('Links to domains and workspaces', () => {
  it('filters routes by workspace, named and removable', async () => {
    renderAt('/routes?workspace=w1');
    const banner = (await screen.findByText('In workspace', { exact: false })) as HTMLElement;
    expect(await within(banner).findByText('Marketing')).toHaveAttribute('href', '/workspaces/w1');
    expect(mocked.routes).toHaveBeenLastCalledWith(expect.objectContaining({ workspace_id: 'w1' }));
    click('Show every workspace');
    await waitFor(() => expect(mocked.routes).toHaveBeenLastCalledWith(expect.objectContaining({ workspace_id: '' })));
    expect(screen.queryByText('In workspace', { exact: false })).not.toBeInTheDocument();
  });

  it('leads there from the overview and a user', async () => {
    const { unmount } = renderAt('/');
    expect((await screen.findByText('40')).closest('a')).toHaveAttribute('href', '/domains');
    expect(screen.getByText('150').closest('a')).toHaveAttribute('href', '/workspaces');
    unmount();
    renderAt('/users/u1');
    expect(await screen.findByText('Personal')).toHaveAttribute('href', '/workspaces/w1');
    expect(within(screen.getByRole('main')).getByRole('link', { name: 'Domains' })).toHaveAttribute('href', '/domains?owner=u1');
  });

  it('leads there from a route, if it has a workspace', async () => {
    const { unmount } = renderAt('/routes/r1');
    expect(await screen.findByText('Personal')).toHaveAttribute('href', '/workspaces/w1');
    expect(screen.getByText('go.acme.com')).toHaveAttribute('href', '/domains/d1');
    unmount();
    mocked.route.mockResolvedValue(route({ workspace_id: null, workspace: null }));
    renderAt('/routes/r1');
    await screen.findByText('go.acme.com');
    expect(fact('Workspace')).toHaveTextContent('—');
  });
});
