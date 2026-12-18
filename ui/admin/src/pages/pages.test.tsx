import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { api } from '../api';
import { entry, overview, page, PLANS, renderAt, route, userDetail, userPlan } from '../testUtils';

jest.mock('../config/keycloak', () => ({
  currentUser: () => ({ id: 'admin-1', email: 'alice@shortas.com' }),
  signOut: jest.fn(),
  token: async () => 'token',
}));

jest.mock('../api', () => {
  const actual = jest.requireActual('../api');
  const fns = [
    'overview', 'users', 'user', 'userPlan', 'plans', 'setPlan', 'setGrant', 'deleteGrant', 'blockUser',
    'unblockUser', 'routes', 'route', 'blockRoute', 'unblockRoute', 'audit',
  ];
  return { ...actual, api: Object.fromEntries(fns.map((f) => [f, jest.fn()])) };
});

const mocked = api as jest.Mocked<typeof api>;

beforeEach(() => {
  mocked.overview.mockResolvedValue(overview());
  mocked.plans.mockResolvedValue(PLANS);
  mocked.users.mockResolvedValue(page([userDetail()]));
  mocked.user.mockResolvedValue(userDetail());
  mocked.userPlan.mockResolvedValue(userPlan());
  mocked.routes.mockResolvedValue(page([route()]));
  mocked.route.mockResolvedValue(route());
  mocked.audit.mockResolvedValue(page([]));
  for (const write of ['setPlan', 'setGrant', 'deleteGrant', 'blockUser', 'unblockUser', 'blockRoute', 'unblockRoute'] as const) {
    mocked[write].mockResolvedValue(undefined);
  }
});

const rowOf = (text: string) => screen.getByText(text).closest('tr') as HTMLElement;

describe('Overview', () => {
  it('shows users per plan and routes by status', async () => {
    renderAt('/');
    expect(await screen.findByText('135')).toBeInTheDocument();
    expect(within(rowOf('Free')).getByText('120')).toBeInTheDocument();
    expect(within(rowOf('Pro')).getByText('15')).toBeInTheDocument();
    expect(within(rowOf('Active')).getByText('964')).toBeInTheDocument();
    expect(within(rowOf('Blocked by safety check')).getByText('4')).toBeInTheDocument();
    expect(within(rowOf('Blocked by administrator')).getByText('2')).toBeInTheDocument();
    expect(within(rowOf('Suspended by plan')).getByText('30')).toBeInTheDocument();
    expect(screen.getByText('Blocked by administrator').closest('a')).toHaveAttribute('href', '/routes?status=admin');
    expect(screen.getByText('Free').closest('a')).toHaveAttribute('href', '/users?plan=p-free');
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
    await screen.findByText('Entitlements');
    fireEvent.change(screen.getByLabelText('Grant key'), { target: { value: 'mcp' } });
    fireEvent.change(screen.getByLabelText('Grant value'), { target: { value: 'true' } });
    fireEvent.click(screen.getByRole('button', { name: 'Grant' }));
    await waitFor(() => expect(mocked.setGrant).toHaveBeenCalledWith('u1', 'mcp', true));
    expect(await screen.findByText('Granted mcp: on')).toBeInTheDocument();
  });

  it('grants an unlimited limit', async () => {
    renderAt('/users/u1');
    await screen.findByText('Entitlements');
    fireEvent.change(screen.getByLabelText('Grant key'), { target: { value: 'routes' } });
    fireEvent.change(screen.getByLabelText('Grant value'), { target: { value: 'unlimited' } });
    fireEvent.click(screen.getByRole('button', { name: 'Grant' }));
    await waitFor(() => expect(mocked.setGrant).toHaveBeenCalledWith('u1', 'routes', null));
  });

  it('refuses an invalid grant without calling the API', async () => {
    renderAt('/users/u1');
    await screen.findByText('Entitlements');
    fireEvent.change(screen.getByLabelText('Grant key'), { target: { value: 'routes' } });
    fireEvent.change(screen.getByLabelText('Grant value'), { target: { value: '-5' } });
    fireEvent.click(screen.getByRole('button', { name: 'Grant' }));
    expect(await screen.findByRole('alert')).toHaveTextContent("'routes' is a limit");
    fireEvent.change(screen.getByLabelText('Grant key'), { target: { value: 'mcp' } });
    fireEvent.change(screen.getByLabelText('Grant value'), { target: { value: '10' } });
    fireEvent.click(screen.getByRole('button', { name: 'Grant' }));
    expect(await screen.findByRole('alert')).toHaveTextContent("'mcp' is a feature");
    expect(mocked.setGrant).not.toHaveBeenCalled();
  });

  it('removes a grant', async () => {
    mocked.userPlan.mockResolvedValue(
      userPlan([{ key: 'routes', value: 500, createdBy: 'admin-1', createdAt: '2026-12-01T00:00:00Z' }])
    );
    renderAt('/users/u1');
    fireEvent.click(await screen.findByRole('button', { name: 'Remove grant' }));
    await waitFor(() => expect(mocked.deleteGrant).toHaveBeenCalledWith('u1', 'routes'));
  });

  it('changes the plan', async () => {
    renderAt('/users/u1');
    await screen.findByText('Entitlements');
    await waitFor(() => expect(screen.getByRole('option', { name: 'Pro' })).toBeInTheDocument());
    fireEvent.change(screen.getByRole('combobox', { name: 'Plan' }), { target: { value: 'p-pro' } });
    await waitFor(() => expect(mocked.setPlan).toHaveBeenCalledWith('u1', 'p-pro'));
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
        blockedAt: '2026-12-17T00:00:00Z',
        blockedReason: 'spam campaign',
        blockedBy: 'admin-1',
        blockedByEmail: 'alice@shortas.com',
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

  it('offers no block for administrators or yourself', async () => {
    mocked.user.mockResolvedValue(userDetail({ id: 'admin-2', isAdmin: true }));
    const { unmount } = renderAt('/users/admin-2');
    expect(await screen.findByText('System administrators cannot be blocked.')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Block user' })).not.toBeInTheDocument();
    unmount();
    mocked.user.mockResolvedValue(userDetail({ id: 'admin-1' }));
    renderAt('/users/admin-1');
    expect(await screen.findByText('You cannot block yourself.')).toBeInTheDocument();
  });

  it("shows the user's history", async () => {
    mocked.audit.mockResolvedValue(page([entry({ action: 'user.block', targetType: 'user', targetId: 'u1', reason: 'spam' })]));
    renderAt('/users/u1');
    expect(await screen.findByText('Blocked user')).toBeInTheDocument();
    expect(mocked.audit).toHaveBeenCalledWith({ targetType: 'user', targetId: 'u1' });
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
    expect(mocked.routes).toHaveBeenCalledWith(expect.objectContaining({ status: 'admin', owner: 'u1' }));
    expect(screen.getByLabelText('Status')).toHaveValue('admin');
  });

  it('loads the next page', async () => {
    mocked.routes
      .mockResolvedValueOnce(page([route()], 'c1'))
      .mockResolvedValueOnce(page([route({ id: '2', link: 'summer' })]));
    renderAt('/routes');
    fireEvent.click(await screen.findByRole('button', { name: 'Load more' }));
    expect(await screen.findByText('https://go.acme.com/summer')).toBeInTheDocument();
    expect(mocked.routes).toHaveBeenLastCalledWith(expect.objectContaining({ cursor: 'c1' }));
    expect(screen.queryByRole('button', { name: 'Load more' })).not.toBeInTheDocument();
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
      route({ status: 'admin', adminBlockedAt: '2026-12-18T09:00:00Z', adminBlockedBy: 'admin-1', adminBlockReason: 'phishing' })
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

  it('offers unblock for a safety block but not for a plan suspension', async () => {
    mocked.route.mockResolvedValue(route({ status: 'safety', threat: 'MALWARE' }));
    const { unmount } = renderAt('/routes/11111111-1111-1111-1111-111111111111');
    expect(await screen.findByText('Blocked by safety check: MALWARE')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Unblock route' })).toBeInTheDocument();
    unmount();
    mocked.route.mockResolvedValue(route({ status: 'plan' }));
    renderAt('/routes/11111111-1111-1111-1111-111111111111');
    expect(await screen.findByText(/Suspended by the Owner's plan/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Unblock route' })).not.toBeInTheDocument();
  });
});

describe('Audit', () => {
  it('filters by administrator', async () => {
    mocked.audit.mockResolvedValue(page([entry(), entry({ id: 'a2', actorId: 'admin-2', actorEmail: 'bob@shortas.com' })]));
    renderAt('/audit');
    fireEvent.click(await screen.findByRole('button', { name: 'bob@shortas.com' }));
    await waitFor(() => expect(mocked.audit).toHaveBeenLastCalledWith(expect.objectContaining({ actor: 'admin-2' })));
    fireEvent.click(await screen.findByRole('button', { name: 'Show every administrator' }));
    await waitFor(() => expect(mocked.audit).toHaveBeenLastCalledWith(expect.objectContaining({ actor: '' })));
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
    expect(screen.getByText(/route 1111/)).toHaveAttribute('href', '/routes/11111111-1111-1111-1111-111111111111');
    expect(screen.getByText('{"adminBlocked":false} → {"adminBlocked":true}')).toBeInTheDocument();
  });
});
