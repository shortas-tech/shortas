import type { Mocked } from 'vitest';
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { BrowserRouter } from 'react-router-dom';
import { AdminRoutes } from '../App';
import { AdminRoute, api, Page } from '../api';
import { entry, flaggedRoute, MALWARE, overview, page, PLANS, renderAt, route, userDetail, userPlan } from '../testUtils';

vi.mock('../config/auth', () => ({
  currentUser: () => ({ id: 'admin-1', email: 'alice@shortas.com' }),
  signOut: vi.fn(),
  token: async () => 'token',
}));

vi.mock('../api', async () => {
  const actual = await vi.importActual<typeof import('../api')>('../api');
  const fns = [
    'overview', 'users', 'user', 'userPlan', 'plans', 'setPlan', 'setGrant', 'deleteGrant', 'blockUser',
    'unblockUser', 'routes', 'route', 'blockRoute', 'unblockRoute', 'audit', 'reviews', 'keepBlocked',
  ];
  return { ...actual, api: Object.fromEntries(fns.map((f) => [f, vi.fn()])) };
});

const mocked = api as Mocked<typeof api>;

beforeEach(() => {
  mocked.overview.mockResolvedValue(overview());
  mocked.plans.mockResolvedValue(PLANS);
  mocked.users.mockResolvedValue(page([userDetail()]));
  mocked.user.mockResolvedValue(userDetail());
  mocked.userPlan.mockResolvedValue(userPlan());
  mocked.routes.mockResolvedValue(page([route()]));
  mocked.route.mockResolvedValue(route());
  mocked.audit.mockResolvedValue(page([]));
  mocked.reviews.mockResolvedValue(page([flaggedRoute()]));
  for (const write of ['setPlan', 'setGrant', 'deleteGrant', 'blockUser', 'unblockUser', 'blockRoute', 'unblockRoute', 'keepBlocked'] as const) {
    mocked[write].mockResolvedValue(undefined);
  }
});

/** Confirms the open dialog with its own button. */
const confirm = (action: string) =>
  fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: action }));

const many = (n: number) => Array.from({ length: n }, (_, i) => i + 1);

const rowOf = (text: string) => screen.getByText(text).closest('tr') as HTMLElement;

describe('Overview', () => {
  const barOf = (name: string) => screen.getByText(name).closest('li') as HTMLElement;

  it('shows users per plan and routes by status', async () => {
    renderAt('/');
    expect(await screen.findByText('135')).toBeInTheDocument();
    expect(within(barOf('Free')).getByText('120')).toBeInTheDocument();
    expect(within(barOf('Pro')).getByText('15')).toBeInTheDocument();
    expect(within(barOf('Active')).getByText('964')).toBeInTheDocument();
    expect(within(barOf('Blocked by safety check')).getByText('4')).toBeInTheDocument();
    expect(within(barOf('Blocked by administrator')).getByText('2')).toBeInTheDocument();
    expect(within(barOf('Suspended by plan')).getByText('30')).toBeInTheDocument();
    expect(screen.getByText('Blocked by administrator').closest('a')).toHaveAttribute('href', '/routes?status=admin');
    expect(screen.getByText('Free').closest('a')).toHaveAttribute('href', '/users?plan=p-free');
  });

  it('leads with the routes that wait for review', async () => {
    renderAt('/');
    const waiting = (await screen.findByText('3 routes waiting for review')).parentElement as HTMLElement;
    expect(within(waiting).getByRole('link', { name: 'Review' })).toHaveAttribute('href', '/review');
    expect(waiting.compareDocumentPosition(screen.getByText('Blocked users'))).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    expect(waiting.previousElementSibling!.tagName).toBe('HEADER');
  });

  it.each([
    [1, '1 route waiting for review'],
    [0, 'Nothing needs review.'],
  ])('says how many wait when that is %s', async (waitingForReview, text) => {
    mocked.overview.mockResolvedValue({ ...overview(), waiting_for_review: waitingForReview });
    renderAt('/');
    expect(await screen.findByText(text)).toBeInTheDocument();
  });

  it('leaves the review row out when the API sends no count', async () => {
    mocked.overview.mockResolvedValue({ ...overview(), waiting_for_review: undefined });
    renderAt('/');
    expect(await screen.findByText('Blocked users')).toBeInTheDocument();
    expect(screen.queryByText(/review\b/)).not.toBeInTheDocument();
  });

  it('pages the plans when there are many', async () => {
    const plans = many(12).map((i) => ({ plan_id: `p${i}`, key: `k${i}`, name: `Plan ${i}`, users: 1 }));
    mocked.overview.mockResolvedValue({ ...overview(), users_by_plan: plans });
    renderAt('/');
    expect(await screen.findByText('Plan 10')).toBeInTheDocument();
    expect(screen.queryByText('Plan 11')).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Next' }));
    expect(screen.getByText('Plan 12')).toBeInTheDocument();
    expect(screen.getByText('11–12 of 12')).toBeInTheDocument();
  });

  it('shows the error when the overview fails', async () => {
    mocked.overview.mockRejectedValue({ response: { data: { message: 'Forbidden: admin only' } } });
    renderAt('/');
    expect(await screen.findByText('Forbidden: admin only')).toBeInTheDocument();
  });
});

describe('Users', () => {
  it('searches and filters blocked users', async () => {
    renderAt('/users');
    expect(await screen.findByText('spammer@acme.com')).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText('Search by email or name'), { target: { value: 'acme' } });
    fireEvent.click(screen.getByRole('button', { name: 'Search' }));
    await waitFor(() => expect(mocked.users).toHaveBeenLastCalledWith(expect.objectContaining({ q: 'acme' })));
    fireEvent.change(screen.getByLabelText('Blocked'), { target: { value: 'true' } });
    await waitFor(() =>
      expect(mocked.users).toHaveBeenLastCalledWith(expect.objectContaining({ q: 'acme', blocked: true }))
    );
  });

  it('links a user to their routes', async () => {
    renderAt('/users/u1');
    expect(await screen.findByText('40 routes')).toHaveAttribute('href', '/routes?owner=u1');
  });

  it('grants a feature', async () => {
    renderAt('/users/u1');
    await screen.findByText('Plan and entitlements');
    fireEvent.change(screen.getByLabelText('Grant key'), { target: { value: 'mcp' } });
    fireEvent.change(screen.getByLabelText('Grant value'), { target: { value: 'true' } });
    fireEvent.click(screen.getByRole('button', { name: 'Grant' }));
    expect(within(screen.getByRole('dialog')).getByText('mcp').closest('tr')).toHaveTextContent('mcpoffon');
    expect(mocked.setGrant).not.toHaveBeenCalled();
    confirm('Set grant');
    await waitFor(() => expect(mocked.setGrant).toHaveBeenCalledWith('u1', 'mcp', true));
    expect(await screen.findByText('Granted mcp: on')).toBeInTheDocument();
  });

  it('grants an unlimited limit', async () => {
    renderAt('/users/u1');
    await screen.findByText('Plan and entitlements');
    fireEvent.change(screen.getByLabelText('Grant key'), { target: { value: 'routes' } });
    fireEvent.change(screen.getByLabelText('Grant value'), { target: { value: 'unlimited' } });
    fireEvent.click(screen.getByRole('button', { name: 'Grant' }));
    confirm('Set grant');
    await waitFor(() => expect(mocked.setGrant).toHaveBeenCalledWith('u1', 'routes', null));
  });

  it('refuses an invalid grant without calling the API', async () => {
    renderAt('/users/u1');
    await screen.findByText('Plan and entitlements');
    fireEvent.change(screen.getByLabelText('Grant key'), { target: { value: 'routes' } });
    fireEvent.change(screen.getByLabelText('Grant value'), { target: { value: '-5' } });
    fireEvent.click(screen.getByRole('button', { name: 'Grant' }));
    expect(await screen.findByRole('alert')).toHaveTextContent("'routes' is a limit");
    fireEvent.change(screen.getByLabelText('Grant key'), { target: { value: 'mcp' } });
    fireEvent.change(screen.getByLabelText('Grant value'), { target: { value: '10' } });
    fireEvent.click(screen.getByRole('button', { name: 'Grant' }));
    expect(await screen.findByRole('alert')).toHaveTextContent("'mcp' is a feature");
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(mocked.setGrant).not.toHaveBeenCalled();
  });

  it('shows how much of each limit is used and suspended', async () => {
    mocked.userPlan.mockResolvedValue({
      ...userPlan(),
      entitlements: { plan_key: 'free', values: { routes: 50, custom_domains: null, monthly_clicks: 10000 } },
      usage: { routes: { used: 60, suspended: 10 }, custom_domains: { used: 3, suspended: 0 }, monthly_clicks: { used: 7200, suspended: 0 } },
      click_usage: { used: 7200, resets_at: '2027-01-01T00:00:00Z' },
    });
    renderAt('/users/u1');
    await screen.findByText('Plan and entitlements');
    const used = (key: string) =>
      screen.getByText(key, { selector: '.address' }).closest('tr')!.querySelector('[data-label="Used"]');
    expect(used('routes')).toHaveTextContent('60 of 5010 suspended');
    expect(used('custom_domains')!.textContent).toBe('3');
    expect(used('monthly_clicks')!.textContent).toBe('7,200 of 10,000');
    expect(used('workspace_members')).toHaveTextContent('—');
    expect(used('mcp')).toHaveTextContent('—');
  });

  it('says when the click count is not known', async () => {
    mocked.userPlan.mockResolvedValue({
      ...userPlan(),
      usage: { routes: { used: 40, suspended: 0 } },
      click_usage: { used: null, resets_at: '2027-01-01T00:00:00Z' },
    });
    renderAt('/users/u1');
    await screen.findByText('Plan and entitlements');
    const row = (key: string) => screen.getByText(key, { selector: '.address' }).closest('tr') as HTMLElement;
    expect(within(row('monthly_clicks')).getByText('unknown')).toBeInTheDocument();
    expect(within(row('routes')).getByText('40 of 50')).toBeInTheDocument();
  });

  it('removes a grant', async () => {
    mocked.userPlan.mockResolvedValue(
      userPlan([{ key: 'routes', value: 500, created_by: 'admin-1', created_at: '2026-12-01T00:00:00Z' }])
    );
    renderAt('/users/u1');
    fireEvent.click(await screen.findByRole('button', { name: 'Remove grant' }));
    expect(within(screen.getByRole('dialog')).getByText('routes').closest('tr')).toHaveTextContent('routes50050');
    expect(mocked.deleteGrant).not.toHaveBeenCalled();
    confirm('Remove grant');
    await waitFor(() => expect(mocked.deleteGrant).toHaveBeenCalledWith('u1', 'routes'));
  });

  const pickPro = async () => {
    await screen.findByText('Plan and entitlements');
    await waitFor(() => expect(screen.getByRole('option', { name: 'Pro' })).toBeInTheDocument());
    fireEvent.change(screen.getByRole('combobox', { name: 'Plan' }), { target: { value: 'p-pro' } });
    return screen.getByRole('dialog');
  };

  it('changes the plan once the values it changes are confirmed', async () => {
    renderAt('/users/u1');
    const dialog = await pickPro();
    expect(within(dialog).getByText('routes').closest('tr')).toHaveTextContent('routes501,000');
    expect(within(dialog).getByText('mcp').closest('tr')).toHaveTextContent('mcpoffon');
    expect(within(dialog).queryByText('workspaces')).not.toBeInTheDocument();
    expect(within(dialog).queryByText(/billing/)).not.toBeInTheDocument();
    expect(mocked.setPlan).not.toHaveBeenCalled();
    confirm('Change plan');
    await waitFor(() => expect(mocked.setPlan).toHaveBeenCalledWith('u1', 'p-pro'));
    expect(await screen.findByText('Plan changed')).toBeInTheDocument();
  });

  it('keeps the plan when the change is cancelled', async () => {
    renderAt('/users/u1');
    await pickPro();
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(screen.getByRole('combobox', { name: 'Plan' })).toHaveValue('p-free');
    expect(mocked.setPlan).not.toHaveBeenCalled();
  });

  it('leaves out a value whose grant outweighs the plan, and warns about billing', async () => {
    mocked.userPlan.mockResolvedValue({
      ...userPlan([{ key: 'routes', value: 500, created_by: 'admin-1', created_at: '2026-12-01T00:00:00Z' }]),
      managed_by_billing: true,
      billing_note: 'The next subscription event replaces a plan set here.',
    });
    renderAt('/users/u1');
    const dialog = await pickPro();
    expect(within(dialog).queryByText('routes')).not.toBeInTheDocument();
    expect(within(dialog).getByText('conversions')).toBeInTheDocument();
    expect(within(dialog).getByText(/next subscription event replaces/)).toBeInTheDocument();
  });

  it('states what blocking the user affects', async () => {
    mocked.user.mockResolvedValue(userDetail({ owned_workspaces: 2 }));
    renderAt('/users/u1');
    fireEvent.click(await screen.findByRole('button', { name: 'Block user' }));
    expect(screen.getByRole('dialog')).toHaveTextContent('40 routes in 2 workspaces they own will stop redirecting');
  });

  it('shows the grants of each user', async () => {
    mocked.users.mockResolvedValue(
      page([
        userDetail({ grants: [{ key: 'routes', value: 500 }, { key: 'workspaces', value: null }] }),
        userDetail({ id: 'u2', email: 'plain@acme.com', plan_name: 'Pro' }),
      ])
    );
    renderAt('/users');
    await screen.findByText('spammer@acme.com');
    expect(within(rowOf('spammer@acme.com')).getByText('routes: 500')).toBeInTheDocument();
    expect(within(rowOf('spammer@acme.com')).getByText('workspaces: unlimited')).toBeInTheDocument();
    expect(within(rowOf('plain@acme.com')).queryByText(/routes:/)).not.toBeInTheDocument();
  });

  it('keeps the focus in a dialog and gives it back', async () => {
    renderAt('/users/u1');
    const open = await screen.findByRole('button', { name: 'Block user' });
    open.focus();
    fireEvent.click(open);
    const dialog = screen.getByRole('dialog');
    const reason = within(dialog).getByLabelText('Reason');
    const last = within(dialog).getByRole('button', { name: 'Block user' });
    expect(reason).toHaveFocus();
    fireEvent.keyDown(reason, { key: 'Tab', shiftKey: true });
    expect(last).toHaveFocus();
    fireEvent.keyDown(last, { key: 'Tab' });
    expect(reason).toHaveFocus();
    fireEvent.keyDown(reason, { key: 'Escape' });
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(open).toHaveFocus();
  });

  it('pages the owned workspaces', async () => {
    mocked.user.mockResolvedValue(
      userDetail({
        workspaces: many(25).map((i) => ({ id: `w${i}`, name: `Workspace ${i}`, type: 'team', members: 1, routes: 0 })),
      })
    );
    renderAt('/users/u1');
    expect(await screen.findByText('Workspace 10')).toBeInTheDocument();
    expect(screen.queryByText('Workspace 11')).not.toBeInTheDocument();
    const pager = screen.getByRole('navigation', { name: 'Owned workspaces pages' });
    expect(pager).toHaveTextContent('1–10 of 25');
    fireEvent.click(within(pager).getByRole('button', { name: 'Next' }));
    fireEvent.click(within(pager).getByRole('button', { name: 'Next' }));
    expect(screen.getByText('Workspace 25')).toBeInTheDocument();
    expect(pager).toHaveTextContent('21–25 of 25');
    expect(within(pager).getByRole('button', { name: 'Next' })).toBeDisabled();
  });

  it('needs a reason to block a user, then blocks', async () => {
    renderAt('/users/u1');
    fireEvent.click(await screen.findByRole('button', { name: 'Block user' }));
    const dialog = screen.getByRole('dialog');
    fireEvent.click(within(dialog).getByRole('button', { name: 'Block user' }));
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('Enter a reason');
    expect(mocked.blockUser).not.toHaveBeenCalled();

    fireEvent.change(within(dialog).getByLabelText('Reason'), { target: { value: '  spam campaign ' } });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Block user' }));
    await waitFor(() => expect(mocked.blockUser).toHaveBeenCalledWith('u1', 'spam campaign'));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  });

  it('cancelling the dialog blocks nothing', async () => {
    renderAt('/users/u1');
    fireEvent.click(await screen.findByRole('button', { name: 'Block user' }));
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(mocked.blockUser).not.toHaveBeenCalled();
  });

  it('unblocks a blocked user and shows the API refusal', async () => {
    mocked.user.mockResolvedValue(
      userDetail({
        blocked_at: '2026-12-17T00:00:00Z',
        blocked_reason: 'spam campaign',
        blocked_by: 'admin-1',
        blocked_by_email: 'alice@shortas.com',
      })
    );
    mocked.unblockUser.mockRejectedValue({ response: { data: { message: 'Audit log unavailable' } } });
    renderAt('/users/u1');
    expect(await screen.findByText(/by alice@shortas\.com: spam campaign/)).toBeInTheDocument();
    expect(screen.queryByText(/by admin-1/)).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Unblock user' }));
    const dialog = screen.getByRole('dialog');
    fireEvent.change(within(dialog).getByLabelText('Reason'), { target: { value: 'appeal accepted' } });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Unblock user' }));
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('Audit log unavailable');
  });

  it('starts with the plan and offers the block after the workspaces', async () => {
    renderAt('/users/u1');
    await screen.findByText('Plan and entitlements');
    const main = within(screen.getByRole('main'));
    expect(main.getAllByRole('heading', { level: 2 }).map((h) => h.textContent)).toEqual([
      'Plan and entitlements',
      'Owned workspaces',
      'Access',
      'History',
    ]);
    const access = screen.getByText('Access').closest('section') as HTMLElement;
    expect(within(access).getByRole('button', { name: 'Block user' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Unblock user' })).not.toBeInTheDocument();
  });

  it('shows a block directly below the header, and only there', async () => {
    mocked.user.mockResolvedValue(
      userDetail({ blocked_at: '2026-12-17T00:00:00Z', blocked_reason: 'Spam campaign', blocked_by_email: 'alice@shortas.com' })
    );
    renderAt('/users/u1');
    const notice = (await screen.findByText(/Spam campaign/)).closest('.notice') as HTMLElement;
    expect(notice.previousElementSibling!.tagName).toBe('HEADER');
    expect(notice).toHaveTextContent('alice@shortas.com');
    expect(within(notice).getByRole('button', { name: 'Unblock user' })).toBeInTheDocument();
    expect(screen.getAllByRole('button', { name: /block user/i })).toHaveLength(1);
    expect(screen.getByText('Access').closest('section')).toHaveTextContent('Blocked. See the top of the page.');
  });

  it('says that billing manages the plan', async () => {
    mocked.userPlan.mockResolvedValue({ ...userPlan(), managed_by_billing: true, billing_note: 'Managed by billing.' });
    renderAt('/users/u1');
    expect(await screen.findByText('Managed by billing.')).toBeInTheDocument();
  });

  it('offers no block for administrators or yourself', async () => {
    mocked.user.mockResolvedValue(userDetail({ id: 'admin-2', is_admin: true }));
    const { unmount } = renderAt('/users/admin-2');
    expect(await screen.findByText('System administrators cannot be blocked.')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Block user' })).not.toBeInTheDocument();
    unmount();
    mocked.user.mockResolvedValue(userDetail({ id: 'admin-1' }));
    renderAt('/users/admin-1');
    expect(await screen.findByText('You cannot block yourself.')).toBeInTheDocument();
  });

  it("shows the user's history", async () => {
    mocked.audit.mockResolvedValue(page([entry({ action: 'user.block', target_type: 'user', target_id: 'u1', reason: 'spam' })]));
    renderAt('/users/u1');
    expect(await screen.findByText('Blocked user')).toBeInTheDocument();
    expect(mocked.audit).toHaveBeenCalledWith({ target_type: 'user', target_id: 'u1', limit: 20, cursor: '' });
    expect(screen.queryByRole('navigation', { name: 'History pages' })).not.toBeInTheDocument();
    expect(screen.getByText('History').closest('.ledger-head')).toHaveTextContent('History1');
  });

  it('lists changes with a reason, with values, with both and with neither', async () => {
    const at = { target_type: 'user' as const, target_id: 'u1' };
    const plan = { action: 'user.plan.set' as const, before: { plan_id: 'p-free' }, after: { plan_id: 'p-pro' } };
    const bare = { action: 'user.unblock' as const, before: {}, after: {} };
    mocked.audit.mockResolvedValue(
      page([
        entry({ id: '1', ...at, ...bare, reason: 'appeal' }),
        entry({ id: '2', ...at, ...plan, reason: null }),
        entry({ id: '3', ...at, ...plan, reason: 'sales' }),
        entry({ id: '4', ...at, ...bare, reason: null }),
      ])
    );
    renderAt('/users/u1');
    const section = (await screen.findByText('Reason: appeal')).closest('section') as HTMLElement;
    const rows = within(section).getAllByRole('listitem').filter((li) => li.className === 'history-row');
    expect(rows).toHaveLength(4);
    expect(rows[0]).not.toHaveTextContent('Free to Pro');
    await waitFor(() => expect(rows[1]).toHaveTextContent('Free to Pro'));
    expect(rows[1]).not.toHaveTextContent('Reason');
    expect(rows[2]).toHaveTextContent('Reason: sales');
    expect(rows[2]).toHaveTextContent('Free to Pro');
    expect(rows[3]).not.toHaveTextContent('Reason');
  });

  it('pages a long history, without a count', async () => {
    const change = (id: string, reason: string) =>
      entry({ id, action: 'user.block', target_type: 'user', target_id: 'u1', reason });
    mocked.audit.mockImplementation(async ({ cursor }) =>
      cursor ? page([change('a2', 'older')]) : page([change('a1', 'newer')], 'c1')
    );
    renderAt('/users/u1');
    expect(await screen.findByText('Reason: newer')).toBeInTheDocument();
    const header = screen.getByText('History').closest('.ledger-head');
    expect(header).toHaveTextContent(/^History$/);
    const pager = screen.getByRole('navigation', { name: 'History pages' });
    fireEvent.click(within(pager).getByRole('button', { name: 'Next' }));
    expect(await screen.findByText('Reason: older')).toBeInTheDocument();
    expect(screen.queryByText('Reason: newer')).not.toBeInTheDocument();
    expect(header).toHaveTextContent(/^History$/);
    fireEvent.click(within(pager).getByRole('button', { name: 'Previous' }));
    expect(await screen.findByText('Reason: newer')).toBeInTheDocument();
  });
});

describe('Routes', () => {
  it('filters by status', async () => {
    renderAt('/routes');
    expect(await screen.findByText('https://go.acme.com/spring')).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText('Status'), { target: { value: 'safety' } });
    await waitFor(() => expect(mocked.routes).toHaveBeenLastCalledWith(expect.objectContaining({ status: 'safety' })));
  });

  it('takes the status and owner from the link', async () => {
    renderAt('/routes?status=admin&owner=u1');
    await screen.findByText('https://go.acme.com/spring');
    expect(mocked.routes).toHaveBeenCalledWith(expect.objectContaining({ status: 'admin', owner_id: 'u1' }));
    expect(screen.getByLabelText('Status')).toHaveValue('admin');
  });

  /** Three pages of one route each: first, second and third. */
  const threePages = () =>
    mocked.routes.mockImplementation(async ({ cursor }) => {
      if (cursor === 'c2') return page([route({ id: '3', link: 'third' })]);
      if (cursor === 'c1') return page([route({ id: '2', link: 'second' })], 'c2');
      return page([route({ id: '1', link: 'first' })], 'c1');
    });
  const link = (name: string) => screen.findByText(`https://go.acme.com/${name}`);
  const button = (name: string) => screen.getByRole('button', { name });

  it('goes through the pages and back', async () => {
    threePages();
    renderAt('/routes');
    await link('first');
    expect(button('Previous')).toBeDisabled();
    fireEvent.click(button('Next'));
    await link('second');
    expect(screen.queryByText('https://go.acme.com/first')).not.toBeInTheDocument();
    expect(screen.getByText('2–2')).toBeInTheDocument();
    fireEvent.click(button('Next'));
    await link('third');
    expect(button('Next')).toBeDisabled();
    fireEvent.click(button('Previous'));
    await link('second');
    fireEvent.click(button('Previous'));
    await link('first');
    expect(screen.getByText('1–1')).toBeInTheDocument();
  });

  it('shows no page controls for a single page', async () => {
    renderAt('/routes');
    await link('spring');
    expect(screen.queryByRole('navigation', { name: 'Routes pages' })).not.toBeInTheDocument();
  });

  it('returns to the first page when a filter changes', async () => {
    threePages();
    renderAt('/routes');
    await link('first');
    fireEvent.click(button('Next'));
    await link('second');
    fireEvent.change(screen.getByLabelText('Status'), { target: { value: 'safety' } });
    await link('first');
    expect(mocked.routes).toHaveBeenLastCalledWith(expect.objectContaining({ status: 'safety', cursor: '' }));
    expect(button('Previous')).toBeDisabled();
  });

  it('is on the same page after going back from a route', async () => {
    threePages();
    window.history.pushState({}, '', '/routes');
    render(
      <BrowserRouter>
        <AdminRoutes />
      </BrowserRouter>
    );
    await link('first');
    fireEvent.click(button('Next'));
    fireEvent.click(await link('second'));
    await screen.findByText('Route details');
    act(() => window.history.back());
    await link('second');
    expect(screen.getByText('2–2')).toBeInTheDocument();
    fireEvent.click(button('Previous'));
    await link('first');
  });

  it('offers the first page from a copied link', async () => {
    threePages();
    renderAt('/routes?cursor=c1');
    await link('second');
    expect(screen.queryByRole('button', { name: 'Previous' })).not.toBeInTheDocument();
    expect(screen.queryByText(/–/)).not.toBeInTheDocument();
    fireEvent.click(button('First page'));
    await link('first');
    expect(screen.getByText('1–1')).toBeInTheDocument();
  });

  it('drops a response for earlier filters', async () => {
    let late: (p: Page<AdminRoute>) => void = () => undefined;
    mocked.routes.mockImplementation(({ status }) =>
      status === 'safety'
        ? new Promise((resolve) => (late = resolve))
        : Promise.resolve(page([route({ link: status || 'any' })]))
    );
    renderAt('/routes');
    await link('any');
    fireEvent.change(screen.getByLabelText('Status'), { target: { value: 'safety' } });
    fireEvent.change(screen.getByLabelText('Status'), { target: { value: 'plan' } });
    await link('plan');
    await act(async () => late(page([route({ link: 'late' })])));
    expect(screen.queryByText('https://go.acme.com/late')).not.toBeInTheDocument();
    expect(screen.getByText('https://go.acme.com/plan')).toBeInTheDocument();
  });

  it('filters by domain, from the link too, and clears it', async () => {
    renderAt('/routes?domain=go.acme.com');
    await link('spring');
    expect(mocked.routes).toHaveBeenLastCalledWith(expect.objectContaining({ domain: 'go.acme.com' }));
    const field = screen.getByLabelText('Domain');
    expect(field).toHaveValue('go.acme.com');
    fireEvent.change(field, { target: { value: ' other.com ' } });
    fireEvent.click(button('Search'));
    await waitFor(() => expect(mocked.routes).toHaveBeenLastCalledWith(expect.objectContaining({ domain: 'other.com' })));
    fireEvent.click(button('Clear'));
    await waitFor(() => expect(mocked.routes).toHaveBeenLastCalledWith(expect.objectContaining({ domain: '' })));
    expect(field).toHaveValue('');
  });

  it('filters to allowed routes instead of a status', async () => {
    renderAt('/routes?status=safety');
    const status = await screen.findByLabelText('Status');
    fireEvent.change(status, { target: { value: 'allowed' } });
    await waitFor(() => expect(mocked.routes).toHaveBeenLastCalledWith(expect.objectContaining({ allowed: true, status: '' })));
    expect(status).toHaveValue('allowed');
    fireEvent.change(status, { target: { value: 'plan' } });
    await waitFor(() =>
      expect(mocked.routes).toHaveBeenLastCalledWith(expect.objectContaining({ allowed: undefined, status: 'plan' }))
    );
  });

  it("tells a blocked Owner from an administrator's block", async () => {
    const adminBlockedAt = '2026-12-18T09:00:00Z';
    mocked.routes.mockResolvedValue(
      page([
        route({ id: '1', link: 'owner', status: 'admin', owner_blocked: true }),
        route({ id: '2', link: 'admin', status: 'admin', admin_blocked_at: adminBlockedAt }),
        route({ id: '3', link: 'both', status: 'admin', admin_blocked_at: adminBlockedAt, owner_blocked: true }),
      ])
    );
    renderAt('/routes');
    await link('owner');
    expect(within(rowOf('https://go.acme.com/owner')).getByText('Owner blocked')).toBeInTheDocument();
    for (const name of ['admin', 'both']) {
      expect(within(rowOf(`https://go.acme.com/${name}`)).getByText('Blocked by administrator')).toBeInTheDocument();
    }
  });

  it('blocks a route with a reason', async () => {
    renderAt('/routes/11111111-1111-1111-1111-111111111111');
    fireEvent.click(await screen.findByRole('button', { name: 'Block route' }));
    const dialog = screen.getByRole('dialog');
    fireEvent.click(within(dialog).getByRole('button', { name: 'Block route' }));
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('Enter a reason');
    expect(mocked.blockRoute).not.toHaveBeenCalled();
    fireEvent.change(within(dialog).getByLabelText('Reason'), { target: { value: 'phishing' } });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Block route' }));
    await waitFor(() =>
      expect(mocked.blockRoute).toHaveBeenCalledWith('11111111-1111-1111-1111-111111111111', 'phishing')
    );
    expect(await screen.findByText('Route blocked')).toBeInTheDocument();
  });

  it('unblocks an admin-blocked route and shows who blocked it', async () => {
    mocked.route.mockResolvedValue(
      route({ status: 'admin', admin_blocked_at: '2026-12-18T09:00:00Z', admin_blocked_by: 'admin-1', admin_block_reason: 'phishing' })
    );
    renderAt('/routes/11111111-1111-1111-1111-111111111111');
    // No email (the administrator has no user record): the id is shown.
    expect(await screen.findByText(/by admin-1: phishing/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Block route' })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Unblock route' }));
    fireEvent.change(screen.getByLabelText('Reason'), { target: { value: 'false positive' } });
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Unblock route' }));
    await waitFor(() =>
      expect(mocked.unblockRoute).toHaveBeenCalledWith('11111111-1111-1111-1111-111111111111', 'false positive')
    );
  });

  const openUnblock = async (over: Partial<AdminRoute>, action = 'Unblock route') => {
    mocked.route.mockResolvedValue(route(over));
    renderAt('/routes/11111111-1111-1111-1111-111111111111');
    fireEvent.click(await screen.findByRole('button', { name: action }));
    return screen.getByRole('dialog');
  };

  it('allows a safety block of which nothing is known, which can come back', async () => {
    const dialog = await openUnblock({ status: 'safety', safety_blocked: true, threat: 'MALWARE' }, 'Allow route');
    expect(screen.queryByRole('button', { name: 'Unblock route' })).not.toBeInTheDocument();
    expect(screen.getByText('Blocked by safety check: malware')).toBeInTheDocument();
    expect(dialog).toHaveTextContent(
      'Lifts the safety block. The route redirects again within a minute. What was flagged is not known, so nothing is approved: the next check may block the route again.'
    );
  });

  it('allows a safety block under a plan suspension, which stays', async () => {
    const dialog = await openUnblock({ status: 'plan', plan_suspended: true, safety_blocked: true }, 'Allow route');
    expect(dialog).toHaveTextContent('Lifts the safety block. The route stays suspended by plan.');
    expect(dialog).not.toHaveTextContent('redirects again');
  });

  it("unblocks an administrator's block while the Owner is blocked", async () => {
    const dialog = await openUnblock({ status: 'admin', admin_blocked_at: '2026-12-18T09:00:00Z', owner_blocked: true });
    expect(dialog).toHaveTextContent(
      "Lifts the administrator's block. The route stays stopped until its Owner is unblocked."
    );
  });

  it('offers no unblock when only the Owner or the plan stops the route', async () => {
    mocked.route.mockResolvedValue(route({ status: 'admin', owner_blocked: true }));
    const { unmount } = renderAt('/routes/11111111-1111-1111-1111-111111111111');
    expect(await screen.findByRole('link', { name: 'Owner' })).toHaveAttribute('href', '/users/u1');
    expect(screen.queryByRole('button', { name: 'Unblock route' })).not.toBeInTheDocument();
    unmount();
    mocked.route.mockResolvedValue(route({ status: 'plan', plan_suspended: true }));
    renderAt('/routes/11111111-1111-1111-1111-111111111111');
    expect(await screen.findByText(/Suspended by the Owner's plan/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Unblock route' })).not.toBeInTheDocument();
  });
});

describe('Safety decisions on the route page', () => {
  const open = (r: AdminRoute) => {
    mocked.route.mockResolvedValue(r);
    renderAt(`/routes/${r.id}`);
  };
  const reasoned = (reason: string) => fireEvent.change(screen.getByLabelText('Reason'), { target: { value: reason } });

  it('allows exactly the addresses shown', async () => {
    open(flaggedRoute());
    expect(await screen.findByText(MALWARE.url)).toBeInTheDocument();
    expect(screen.getByText(MALWARE.url).closest('a')).toBeNull();
    expect(screen.getByText(/Flagged since .*Last checked/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Allow route' }));
    const dialog = screen.getByRole('dialog');
    expect(dialog).toHaveTextContent('are approved for this route although they are flagged');
    expect(within(dialog).getByText(MALWARE.url)).toBeInTheDocument();
    expect(within(dialog).getByText('malware')).toBeInTheDocument();
    reasoned('false positive');
    confirm('Allow route');
    await waitFor(() => expect(mocked.unblockRoute).toHaveBeenCalledWith(route().id, 'false positive', [MALWARE]));
    expect(await screen.findByText('Allowed https://go.acme.com/spring')).toBeInTheDocument();
  });

  it("lifts both blocks with one Allow, and says so", async () => {
    open(flaggedRoute({ status: 'admin', admin_blocked_at: '2026-12-18T09:00:00Z', admin_blocked_by: 'admin-1' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Allow route' }));
    expect(screen.getByRole('dialog')).toHaveTextContent("Lifts the administrator's block and the safety block.");
    expect(screen.queryByRole('button', { name: 'Unblock route' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Keep blocked' })).not.toBeInTheDocument();
  });

  it('shows an approval with who gave it and why', async () => {
    open(route({
      safety: { ...flaggedRoute().safety!, waiting_since: null, decision: 'allowed', decided_findings: [MALWARE],
        decided_by: 'admin-1', decided_by_email: 'alice@shortas.com', decided_at: '2026-12-18T10:00:00Z', decision_reason: 'our own test page' },
    }));
    expect(await screen.findByText('Allowed by administrator')).toBeInTheDocument();
    expect(screen.getByText(/by alice@shortas.com: our own test page/)).toBeInTheDocument();
    expect(screen.getByText(MALWARE.url)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Allow route' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Block route' })).toBeInTheDocument();
  });

  it('sends no findings once the address is clear', async () => {
    open(flaggedRoute({}, { cleared_at: '2026-12-18T09:00:00Z' }));
    expect(await screen.findByText('No longer flagged')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Allow route' }));
    expect(screen.getByRole('dialog')).toHaveTextContent('Nothing is flagged any more.');
    reasoned('fixed by the owner');
    confirm('Allow route');
    await waitFor(() => expect(mocked.unblockRoute).toHaveBeenCalledWith(route().id, 'fixed by the owner', []));
  });
});

describe('Review', () => {
  const decide = async (button: string) => {
    fireEvent.click(await screen.findByRole('button', { name: button }));
    return screen.getByRole('dialog');
  };
  const reasoned = (reason: string) => fireEvent.change(screen.getByLabelText('Reason'), { target: { value: reason } });

  it('lists what waits with its evidence, and no link to a flagged address', async () => {
    const waitingSince = new Date(Date.now() - 3 * 3_600_000 - 1000).toISOString();
    const both = [MALWARE, { url: MALWARE.url, threat: 'UNWANTED_SOFTWARE' }];
    mocked.reviews.mockResolvedValue(page([flaggedRoute({ plan_suspended: true, status: 'plan' }, { waiting_since: waitingSince, findings: both })]));
    renderAt('/review');
    const row = within((await screen.findByText('https://go.acme.com/spring')).closest('li') as HTMLElement);
    expect(row.getAllByText(MALWARE.url)).toHaveLength(1);
    expect(row.getByText('malware')).toBeInTheDocument();
    expect(row.getByText('unwanted software')).toBeInTheDocument();
    expect(row.getByText('3 hours')).toBeInTheDocument();
    expect(row.getByText('Also suspended by plan')).toBeInTheDocument();
    expect(row.getAllByRole('link').map((a) => a.getAttribute('href'))).toEqual([`/routes/${route().id}`, '/users/u1']);
    expect(screen.getByRole('link', { name: 'Review' })).toHaveAttribute('href', '/review');
  });

  it('lists several flagged addresses, each with its own threat', async () => {
    const second = { url: 'https://other.example/b', threat: 'SOCIAL_ENGINEERING' };
    mocked.reviews.mockResolvedValue(page([flaggedRoute({}, { findings: [MALWARE, second] })]));
    renderAt('/review');
    expect(await screen.findByText('Flagged addresses')).toBeInTheDocument();
    expect(screen.getByText(MALWARE.url).closest('li')).toHaveTextContent(/malware$/);
    expect(screen.getByText(second.url).closest('li')).toHaveTextContent(/phishing$/);
  });

  it('says when a later page has become empty', async () => {
    mocked.reviews.mockResolvedValue(page([]));
    renderAt('/review?cursor=c1');
    expect(await screen.findByText('Nothing is left on this page.')).toBeInTheDocument();
    expect(screen.queryByText('Nothing needs review.')).not.toBeInTheDocument();
  });

  it('gives the focus back when a decision is cancelled', async () => {
    renderAt('/review');
    const allow = await screen.findByRole('button', { name: 'Allow' });
    allow.focus();
    fireEvent.click(allow);
    fireEvent.keyDown(screen.getByLabelText('Reason'), { key: 'Escape' });
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(allow).toHaveFocus();
  });

  it('says when nothing needs review', async () => {
    mocked.reviews.mockResolvedValue(page([]));
    renderAt('/review');
    expect(await screen.findByText('Nothing needs review.')).toBeInTheDocument();
  });

  it('pages, and shows what is no longer flagged or not known', async () => {
    mocked.reviews.mockImplementation(async ({ cursor }) =>
      cursor
        ? page([flaggedRoute({ id: '2', link: 'old' }, { findings: [], flagged_since: null, last_checked_at: null })])
        : page([flaggedRoute({}, { cleared_at: '2026-12-18T09:00:00Z' })], 'c1')
    );
    renderAt('/review');
    expect(await screen.findByText('No longer flagged')).toBeInTheDocument();
    expect(screen.getByText(/Flagged before:/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Next' }));
    expect(await screen.findByText(/^Not known/)).toBeInTheDocument();
    expect(mocked.reviews).toHaveBeenLastCalledWith({ cursor: 'c1' });
  });

  it('keeps a route blocked for a reason, then loads the queue again', async () => {
    renderAt('/review');
    const dialog = await decide('Keep blocked');
    expect(dialog).toHaveTextContent('stays blocked and leaves the review queue');
    expect(within(dialog).getByText(MALWARE.url)).toBeInTheDocument();
    confirm('Keep blocked');
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('Enter a reason');
    expect(mocked.keepBlocked).not.toHaveBeenCalled();
    mocked.reviews.mockResolvedValue(page([]));
    reasoned('phishing kit');
    confirm('Keep blocked');
    expect(await screen.findByText('Nothing needs review.')).toBeInTheDocument();
    expect(mocked.keepBlocked).toHaveBeenCalledWith(route().id, 'phishing kit', [MALWARE]);
    expect(screen.getByRole('status')).toHaveTextContent('Kept https://go.acme.com/spring blocked');
    expect(screen.getByRole('status')).toHaveFocus();
  });

  it('shows the current addresses when a decision is out of date', async () => {
    renderAt('/review');
    await decide('Allow');
    mocked.unblockRoute.mockRejectedValue({ response: { status: 409, data: { message: 'The flagged addresses have changed' } } });
    const second = { url: 'https://other.example/b', threat: 'MALWARE' };
    mocked.reviews.mockResolvedValue(page([flaggedRoute({}, { findings: [MALWARE, second] })]));
    reasoned('looks fine');
    confirm('Allow route');
    expect(await screen.findByText(second.url)).toBeInTheDocument();
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(screen.getByRole('alert')).toHaveTextContent(
      'Nothing was changed on https://go.acme.com/spring. The flagged addresses have changed.'
    );
    expect(screen.getByRole('alert')).toHaveFocus();
  });

  it('keeps the dialog open when the request fails', async () => {
    renderAt('/review');
    const dialog = await decide('Allow');
    mocked.unblockRoute.mockRejectedValue({ response: { status: 500, data: { message: 'Database down' } } });
    reasoned('looks fine');
    confirm('Allow route');
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('Database down');
  });
});

describe('Audit', () => {
  it('filters by administrator', async () => {
    mocked.audit.mockResolvedValue(page([entry(), entry({ id: 'a2', actor_id: 'admin-2', actor_email: 'bob@shortas.com' })]));
    renderAt('/audit');
    fireEvent.click(await screen.findByRole('button', { name: 'bob@shortas.com' }));
    await waitFor(() => expect(mocked.audit).toHaveBeenLastCalledWith(expect.objectContaining({ actor_id: 'admin-2' })));
    fireEvent.click(await screen.findByRole('button', { name: 'Show every administrator' }));
    await waitFor(() => expect(mocked.audit).toHaveBeenLastCalledWith(expect.objectContaining({ actor_id: '' })));
  });

  it('filters by action and an inclusive day range', async () => {
    renderAt('/audit');
    await screen.findByText('No changes match.');
    fireEvent.change(screen.getByLabelText('Action'), { target: { value: 'user.block' } });
    fireEvent.change(screen.getByLabelText('To'), { target: { value: '2026-12-18' } });
    await waitFor(() => {
      const last = mocked.audit.mock.calls[mocked.audit.mock.calls.length - 1][0];
      expect(last.action).toBe('user.block');
      expect(new Date(last.to!).getTime()).toBe(new Date('2026-12-19T00:00:00').getTime());
    });
  });

  it('shows each change with its reason and links its target', async () => {
    mocked.audit.mockResolvedValue(page([entry()]));
    renderAt('/audit');
    expect(await screen.findByText('phishing')).toBeInTheDocument();
    expect(within(rowOf('phishing')).getByText('Blocked route')).toBeInTheDocument();
    expect(screen.getByText('https://go.acme.com/spring')).toHaveAttribute(
      'href',
      '/routes/11111111-1111-1111-1111-111111111111'
    );
    expect(screen.getByText('Block added')).toBeInTheDocument();
  });

  it('links a plan while it exists', async () => {
    const plan = (over: object) => entry({ action: 'plan.update', target_type: 'plan', before: {}, after: {}, ...over });
    mocked.audit.mockResolvedValue(
      page([
        plan({ id: 'a1', target_id: 'p-pro', target_label: 'Pro' }),
        plan({ id: 'a2', target_id: 'p-gone', target_label: 'Old plan', action: 'plan.delete' }),
      ])
    );
    renderAt('/audit');
    await waitFor(() => expect(screen.getByText('Pro').closest('a')).toHaveAttribute('href', '/plans/p-pro'));
    expect(screen.getByText('Old plan').closest('a')).toBeNull();
  });

  it('names plans, and shows a deleted target without a link', async () => {
    mocked.audit.mockResolvedValue(
      page([
        entry({ id: '1', target_label: undefined, target_id: 'gone' }),
        entry({ id: '2', action: 'plan.delete', target_type: 'plan', target_id: 'p-x', target_label: 'Old Pro', before: { key: 'old' } }),
        entry({
          id: '3', action: 'user.plan.set', target_type: 'user', target_id: 'u1', target_label: 'sam@acme.com',
          before: { plan_id: 'p-free' }, after: { plan_id: 'p-pro' },
        }),
      ])
    );
    renderAt('/audit');
    expect((await screen.findByText('route gone')).closest('a')).toBeNull();
    expect(screen.getByText('Old Pro').closest('a')).toBeNull();
    expect(screen.getByText('sam@acme.com')).toHaveAttribute('href', '/users/u1');
    expect(await screen.findByText('Free to Pro')).toBeInTheDocument();
  });
});
