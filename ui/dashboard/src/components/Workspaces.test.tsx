import type { Mock } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import Workspaces from './Workspaces';
import { apiService } from '../services/api';

vi.mock('../services/api', () => ({
  apiService: {
    workspaces: { list: vi.fn(), getMembers: vi.fn() },
    invitations: { listPending: vi.fn() },
    users: { search: vi.fn() },
    plans: { forWorkspace: vi.fn(), swapWorkspace: vi.fn(), swapMember: vi.fn() },
  },
}));
const mockShowToast = vi.fn();
vi.mock('../contexts/AlertContext', () => ({
  useAlert: () => ({ showToast: mockShowToast, showConfirm: vi.fn() }),
}));
vi.mock('../config/auth', () => ({ getUserInfo: () => ({ sub: 'me' }) }));
let mockPlan: any = null;
const mockRefreshEntitlements = vi.fn();
vi.mock('../contexts/WorkspaceContext', () => ({
  useWorkspace: () => ({ entitlements: null, plan: mockPlan, refreshEntitlements: mockRefreshEntitlements }),
}));

const api = apiService as unknown as Record<string, Record<string, Mock>>;

const ws = (id: string, name: string, extra: object = {}) =>
  ({ id, name, description: '', workspace_type: 'User', is_system: false, user_role: 'Owner', ...extra });
const member = (userId: string, role: string, extra: object = {}) =>
  ({ id: `m-${userId}`, user_id: userId, workspace_id: 'w1', role, is_owner: role === 'Owner', is_admin: role !== 'Member', email: `${userId}@x.io`, ...extra });
const userPlan = (workspaces: number, used: number) => ({
  plan: { key: 'free' },
  entitlements: { plan_key: 'free', values: { conversions: false, custom_domains: 1, workspaces, workspace_members: 2 } },
  usage: { custom_domains: { used: 0, suspended: 0 }, workspaces: { used, suspended: 0 } },
});
const ownerEntitlements = (members: number | null, used: number, suspended = false) => ({
  workspace_id: 'w1',
  entitlements: { plan_key: 'free', values: { conversions: false, custom_domains: 1, workspaces: 1, workspace_members: members } },
  suspended,
  member_usage: { used, suspended: 0 },
});

const show = async () => {
  render(<MemoryRouter><Workspaces /></MemoryRouter>);
  await screen.findByRole('heading', { name: 'Alpha' });
};

beforeEach(() => {
  vi.resetAllMocks();
  mockPlan = null;
  api.workspaces.list.mockResolvedValue([ws('w1', 'Alpha'), ws('w2', 'Beta', { suspended_by_plan: true })]);
  api.workspaces.getMembers.mockResolvedValue([member('me', 'Owner')]);
  api.invitations.listPending.mockResolvedValue([]);
  api.plans.forWorkspace.mockResolvedValue(ownerEntitlements(2, 0));
});

describe('creating workspaces', () => {
  it('is locked at the plan limit, with an upgrade hint', async () => {
    mockPlan = userPlan(1, 1);
    await show();
    expect(screen.getByRole('button', { name: /Create Workspace/ })).toBeDisabled();
    expect(screen.getByRole('note')).toHaveTextContent('Your plan allows 1 workspace besides your personal one, and 1 are in use.');
  });

  it('is allowed below the limit', async () => {
    mockPlan = userPlan(10, 1);
    await show();
    expect(screen.getByRole('button', { name: /Create Workspace/ })).toBeEnabled();
    expect(screen.queryByRole('note')).toBeNull();
  });
});

describe('suspended workspaces', () => {
  it('are marked, and the Owner can swap one in place of an active one', async () => {
    api.plans.swapWorkspace.mockResolvedValue(undefined);
    await show();
    expect(screen.getByText('Suspended by plan')).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText('Make Beta active in place of'), { target: { value: 'w1' } });
    await waitFor(() => expect(api.plans.swapWorkspace).toHaveBeenCalledWith('w2', 'w1'));
    await waitFor(() => expect(mockRefreshEntitlements).toHaveBeenCalled());
  });

  it('marks a workspace where my own membership is suspended', async () => {
    api.workspaces.list.mockResolvedValue([ws('w1', 'Alpha', { user_role: 'Member', membership_suspended: true })]);
    await show();
    expect(screen.getByText('Suspended by plan')).toBeInTheDocument();
  });
});

describe('members', () => {
  const openMembers = async () => {
    await show();
    fireEvent.click(screen.getAllByRole('button', { name: /member/ })[0]);
    return screen.findByText(/Members — Alpha/);
  };

  it('can invite while the Owner\'s plan has room', async () => {
    await openMembers();
    expect(await screen.findByText('Invite by email')).toBeInTheDocument();
  });

  it('locks inviting at the member limit, with an upgrade hint', async () => {
    api.plans.forWorkspace.mockResolvedValue(ownerEntitlements(2, 2));
    await openMembers();
    expect(await screen.findByText(/allows 2 members and invitations, and 2 are in use/)).toBeInTheDocument();
    expect(screen.queryByText('Invite by email')).toBeNull();
  });

  it('locks inviting in a suspended workspace', async () => {
    api.plans.forWorkspace.mockResolvedValue(ownerEntitlements(null, 0, true));
    await openMembers();
    expect(await screen.findByText(/read-only/)).toBeInTheDocument();
    expect(screen.queryByText('Invite by email')).toBeNull();
  });

  it('marks suspended members and lets the Owner swap them', async () => {
    api.workspaces.getMembers.mockResolvedValue([
      member('me', 'Owner'),
      member('early', 'Member'),
      member('late', 'Member', { suspended_by_plan: true }),
    ]);
    api.plans.swapMember.mockResolvedValue(undefined);
    await openMembers();
    const swap = await screen.findByLabelText('Restore late@x.io in place of');
    // Beta's card, and the suspended member.
    expect(screen.getAllByText('Suspended by plan')).toHaveLength(2);
    fireEvent.change(swap, { target: { value: 'early' } });
    await waitFor(() => expect(api.plans.swapMember).toHaveBeenCalledWith('w1', 'late', 'early'));
  });
});

describe('actions by role', () => {
  const rowButtons = () =>
    screen.getAllByRole('button').map((b) => b.textContent || b.getAttribute('aria-label')).filter((t) => t !== 'Create Workspace');

  it.each([
    ['Owner', { is_owner: true, is_admin: true }, ['1 member', 'Edit', 'Actions for Alpha']],
    ['Admin', { is_owner: false, is_admin: true }, ['1 member', 'Edit']],
    ['Member', { is_owner: false, is_admin: false }, ['1 member']],
  ])('%s', async (role, extra, buttons) => {
    api.workspaces.list.mockResolvedValue([ws('w1', 'Alpha', { user_role: role })]);
    api.workspaces.getMembers.mockResolvedValue([member('me', role, extra)]);
    await show();
    expect(rowButtons()).toEqual(buttons);
  });

  it('keeps Delete last in the menu', async () => {
    api.workspaces.list.mockResolvedValue([ws('w1', 'Alpha')]);
    await show();
    fireEvent.click(screen.getByRole('button', { name: 'Actions for Alpha' }));
    expect(screen.getAllByRole('menuitem').map((i) => i.textContent)).toEqual(['Delete workspace']);
  });
});
