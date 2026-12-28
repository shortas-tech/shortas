import type { Mocked } from 'vitest';
import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { api } from '../api';
import { entry, impact, page, PLANS, renderAt } from '../testUtils';

vi.mock('../config/auth', () => ({
  currentUser: () => ({ id: 'admin-1', email: 'alice@shortas.com' }),
  signOut: vi.fn(),
  token: async () => 'token',
}));

vi.mock('../api', async () => {
  const actual = await vi.importActual<typeof import('../api')>('../api');
  const fns = ['plans', 'plan', 'createPlan', 'updatePlan', 'previewPlan', 'deletePlan', 'audit'];
  return { ...actual, api: Object.fromEntries(fns.map((f) => [f, vi.fn()])) };
});

const mocked = api as Mocked<typeof api>;
const [FREE, PRO] = PLANS;
const TEAM = { ...PRO, id: 'p-team', key: 'team', name: 'Team', users: 0, linked_to_payment: false };

beforeEach(() => {
  mocked.plans.mockResolvedValue(PLANS);
  mocked.plan.mockResolvedValue(FREE);
  mocked.audit.mockResolvedValue(page([]));
  mocked.previewPlan.mockResolvedValue(impact());
  mocked.createPlan.mockResolvedValue(TEAM);
  mocked.updatePlan.mockResolvedValue(undefined);
  mocked.deletePlan.mockResolvedValue(undefined);
});

const type = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }));
const dialog = () => screen.getByRole('dialog');
const confirm = (name: string) => within(dialog()).getByRole('button', { name });
const open = async (id: string) => {
  renderAt(`/plans/${id}`);
  await screen.findByRole('form', { name: 'Plan' });
};
const refused = (status: number, message: string) => ({ response: { status, data: { message } } });

describe('Plans', () => {
  it('lists plans with their users, linked, and marks', async () => {
    renderAt('/plans');
    const free = (await screen.findByText('Free')).closest('tr') as HTMLElement;
    const pro = screen.getByText('Pro').closest('tr') as HTMLElement;
    expect(within(free).getByText('Free')).toHaveAttribute('href', '/plans/p-free');
    expect(within(free).getByText('120')).toHaveAttribute('href', '/users?plan=p-free');
    expect(within(free).getByText('default')).toBeInTheDocument();
    expect(within(free).queryByText('paid')).not.toBeInTheDocument();
    expect(within(pro).getByText('15')).toBeInTheDocument();
    expect(within(pro).getByText('paid')).toBeInTheDocument();
    expect(within(pro).getByText('9.00 EUR per month')).toBeInTheDocument();
    expect(within(pro).queryByText('default')).not.toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Plans' })).toHaveAttribute('href', '/plans');
  });

  it('pages many plans', async () => {
    mocked.plans.mockResolvedValue(Array.from({ length: 12 }, (_, i) => ({ ...TEAM, id: `p${i}`, name: `Plan ${i + 1}` })));
    renderAt('/plans');
    expect(await screen.findByText('Plan 10')).toBeInTheDocument();
    expect(screen.queryByText('Plan 11')).not.toBeInTheDocument();
    click('Next');
    expect(screen.getByText('Plan 12')).toBeInTheDocument();
  });
});

describe('New plan', () => {
  it('creates a plan with flags, limits and a price', async () => {
    renderAt('/plans/new');
    type('Name', ' Team ');
    type('Key', 'team');
    type('Price', '19.99');
    type('Currency', 'usd');
    type('Billing interval', 'year');
    fireEvent.click(screen.getByLabelText('mcp'));
    type('routes', '500');
    fireEvent.click(screen.getByLabelText('monthly_clicks unlimited'));
    expect(screen.getByLabelText('monthly_clicks')).toBeDisabled();
    mocked.plan.mockResolvedValue(TEAM);
    click('Create plan');
    await waitFor(() =>
      expect(mocked.createPlan).toHaveBeenCalledWith({
        key: 'team',
        name: 'Team',
        price: { amount_cents: 1999, currency: 'USD', interval: 'year' },
        is_default: false,
        entitlements: {
          conversions: false,
          mcp: true,
          api: false,
          custom_domains: 0,
          workspaces: 0,
          workspace_members: 0,
          routes: 500,
          monthly_clicks: null,
        },
      })
    );
    expect(await screen.findByRole('heading', { name: 'Team' })).toBeInTheDocument();
  });

  it.each([
    ['Key', 'Team!', 'Enter a key'],
    ['Name', ' ', 'Enter a name'],
    ['routes', '-5', "'routes' is a limit"],
    ['routes', '', "'routes' is a limit"],
    ['Price', '9.999', 'Enter the price'],
    ['Price', 'free', 'Enter the price'],
    ['Currency', 'EU', 'Enter the currency'],
  ])('refuses %s "%s" without calling the API', async (label, value, message) => {
    renderAt('/plans/new');
    type('Name', 'Team');
    type('Key', 'team');
    type('Price', '9');
    type(label, value);
    click('Create plan');
    expect(await screen.findByRole('alert')).toHaveTextContent(message);
    expect(mocked.createPlan).not.toHaveBeenCalled();
  });

  it('says when the key is taken and keeps what was typed', async () => {
    mocked.createPlan.mockRejectedValue(refused(409, "A plan with key 'free' already exists"));
    renderAt('/plans/new');
    type('Name', 'Free again');
    type('Key', 'free');
    click('Create plan');
    expect(await screen.findByRole('alert')).toHaveTextContent("A plan with key 'free' already exists");
    expect(screen.getByLabelText('Name')).toHaveValue('Free again');
  });
});

describe('Plan', () => {
  it('shows the values, a fixed key and what the price is not', async () => {
    mocked.plan.mockResolvedValue({ ...PRO, entitlements: { ...PRO.entitlements, routes: null } });
    await open('p-pro');
    expect(screen.getByLabelText('Price')).toHaveValue('9.00');
    expect(screen.getByLabelText('routes unlimited')).toBeChecked();
    expect(screen.getByLabelText('custom_domains')).toHaveValue('0');
    expect(screen.getByLabelText('mcp')).toBeChecked();
    expect(screen.queryByLabelText('Key')).not.toBeInTheDocument();
    expect(screen.getByText('pro')).toBeInTheDocument();
    expect(screen.getByText(/changes neither what is charged/)).toHaveTextContent('nor the landing page');
    expect(screen.getByText('15 users')).toHaveAttribute('href', '/users?plan=p-pro');
  });

  it('shows what a lower limit does before saving it', async () => {
    let answer: (i: ReturnType<typeof impact>) => void = () => undefined;
    mocked.previewPlan.mockReturnValue(new Promise((resolve) => (answer = resolve)));
    await open('p-free');
    type('routes', '20');
    click('Review and save');
    expect(within(dialog()).getByText('routes').closest('tr')).toHaveTextContent('routes5020');
    expect(confirm('Save plan')).toBeDisabled();
    fireEvent.submit(dialog());
    expect(mocked.updatePlan).not.toHaveBeenCalled();
    expect(mocked.previewPlan).toHaveBeenCalledWith('p-free', expect.objectContaining({ routes: 20, monthly_clicks: 10000 }));

    answer(
      impact({
        affected_users: 14,
        routes_stopping: 230,
        suspends: { routes: 210, domains: 3, workspaces: 0, members: 1, conversions: 0 },
        losing: { conversions: 0, mcp: 9, api: 0 },
      })
    );
    expect(await within(dialog()).findByText('14 of 120 users affected.')).toBeInTheDocument();
    expect(within(dialog()).getByText('230 routes stop redirecting')).toBeInTheDocument();
    expect(within(dialog()).getByText('Suspended: 210 routes, 3 domains, 1 member')).toBeInTheDocument();
    expect(within(dialog()).getByText('mcp turned off for 9 users')).toBeInTheDocument();
    expect(within(dialog()).queryByText(/lose analytics/)).not.toBeInTheDocument();
    expect(mocked.updatePlan).not.toHaveBeenCalled();

    fireEvent.click(confirm('Save plan'));
    await waitFor(() =>
      expect(mocked.updatePlan).toHaveBeenCalledWith(
        'p-free',
        expect.objectContaining({
          key: 'free',
          is_default: true,
          price: null,
          updated_at: '2026-12-01T10:00:00.123456Z',
          entitlements: expect.objectContaining({ routes: 20 }),
        })
      )
    );
    expect(await screen.findByText('Plan saved')).toBeInTheDocument();
    expect(mocked.plan).toHaveBeenCalledTimes(2);
  });

  it('shows what a higher limit restores', async () => {
    mocked.previewPlan.mockResolvedValue(
      impact({ affected_users: 1, routes_starting: 1, restores: { routes: 1, domains: 0, workspaces: 0, members: 0, conversions: 0 } })
    );
    await open('p-free');
    fireEvent.click(screen.getByLabelText('routes unlimited'));
    click('Review and save');
    expect(await within(dialog()).findByText('1 of 120 users affected.')).toBeInTheDocument();
    expect(within(dialog()).getByText('1 route starts redirecting again')).toBeInTheDocument();
    expect(within(dialog()).getByText('Restored: 1 route')).toBeInTheDocument();
    expect(within(dialog()).getByText('routes').closest('tr')).toHaveTextContent('50unlimited');
  });

  it('needs no preview for a new name', async () => {
    await open('p-free');
    type('Name', 'Starter');
    click('Review and save');
    expect(within(dialog()).getByText('No user is affected.')).toBeInTheDocument();
    expect(within(dialog()).getByText('Name').closest('tr')).toHaveTextContent('NameFreeStarter');
    fireEvent.click(confirm('Save plan'));
    await waitFor(() => expect(mocked.updatePlan).toHaveBeenCalled());
    expect(mocked.previewPlan).not.toHaveBeenCalled();
  });

  it('says that lower click limits are not counted, and only then', async () => {
    await open('p-free');
    type('monthly_clicks', '5000');
    click('Review and save');
    expect(await within(dialog()).findByText(/lose analytics but no links/)).toHaveTextContent('not known');
    fireEvent.click(within(dialog()).getByRole('button', { name: 'Cancel' }));
    expect(mocked.updatePlan).not.toHaveBeenCalled();
    type('monthly_clicks', '20000');
    click('Review and save');
    expect(await within(dialog()).findByText(/None of the 120 users/)).toBeInTheDocument();
    expect(within(dialog()).queryByText(/lose analytics/)).not.toBeInTheDocument();
  });

  it('cannot be saved while the impact is unknown, and tries again', async () => {
    mocked.previewPlan.mockRejectedValueOnce(refused(503, 'took too long'));
    await open('p-free');
    type('routes', '20');
    click('Review and save');
    expect(await within(dialog()).findByRole('alert')).toHaveTextContent('took too long');
    expect(confirm('Save plan')).toBeDisabled();
    fireEvent.click(confirm('Try again'));
    expect(await within(dialog()).findByText(/None of the 120 users/)).toBeInTheDocument();
    expect(confirm('Save plan')).toBeEnabled();
    expect(mocked.updatePlan).not.toHaveBeenCalled();
  });

  it('shows the current plan when someone else saved first', async () => {
    mocked.updatePlan.mockRejectedValue(refused(409, 'changed'));
    await open('p-free');
    type('Name', 'Mine');
    click('Review and save');
    mocked.plan.mockResolvedValue({ ...FREE, name: 'Theirs', updated_at: '2026-12-03T10:00:00Z' });
    fireEvent.click(confirm('Save plan'));
    expect(await screen.findByRole('alert')).toHaveTextContent('Nothing was saved');
    await waitFor(() => expect(screen.getByLabelText('Name')).toHaveValue('Theirs'));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('refuses invalid values and has nothing to save without a change', async () => {
    await open('p-free');
    click('Review and save');
    expect(screen.getByText(/Nothing to save/)).toBeInTheDocument();
    type('routes', 'many');
    click('Review and save');
    expect(screen.getByRole('alert')).toHaveTextContent("'routes' is a limit");
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    click('Undo changes');
    expect(screen.getByLabelText('routes')).toHaveValue('50');
  });

  it('makes a plan the default, with its stored values', async () => {
    mocked.plan.mockResolvedValue(PRO);
    await open('p-pro');
    type('Name', 'Typed');
    expect(screen.getByRole('button', { name: 'Make default' })).toBeDisabled();
    click('Undo changes');
    click('Make default');
    expect(dialog()).toHaveTextContent('New users, and users whose subscription ends, get this plan from now on. Everyone stays');
    expect(mocked.updatePlan).not.toHaveBeenCalled();
    fireEvent.click(confirm('Make default'));
    await waitFor(() =>
      expect(mocked.updatePlan).toHaveBeenCalledWith('p-pro', {
        key: 'pro',
        name: 'Pro',
        price: PRO.price,
        entitlements: PRO.entitlements,
        is_default: true,
        updated_at: PRO.updated_at,
      })
    );
    expect(await screen.findByText('Pro is the default plan')).toBeInTheDocument();
  });

  it('deletes an unused plan once confirmed', async () => {
    mocked.plan.mockResolvedValue(TEAM);
    await open('p-team');
    click('Delete plan');
    expect(mocked.deletePlan).not.toHaveBeenCalled();
    fireEvent.click(confirm('Delete plan'));
    await waitFor(() => expect(mocked.deletePlan).toHaveBeenCalledWith('p-team'));
    expect(await screen.findByRole('heading', { name: 'Plans' })).toBeInTheDocument();
  });

  it.each([
    [{ users: 15 }, 'Because 15 users are on it.'],
    [{ users: 1 }, 'Because 1 user is on it.'],
    [{ is_default: true }, 'Because it is the default plan.'],
    [{ linked_to_payment: true }, 'Because it is linked to a payment product.'],
    [{ users: 2, linked_to_payment: true }, 'Because 2 users are on it and it is linked to a payment product.'],
  ])('does not offer to delete a plan with %j', async (over, why) => {
    mocked.plan.mockResolvedValue({ ...TEAM, ...over });
    await open('p-team');
    expect(screen.getByText(why)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Delete plan' })).not.toBeInTheDocument();
  });

  it("shows the plan's history", async () => {
    mocked.audit.mockResolvedValue(
      page([
        entry({
          action: 'plan.update',
          target_type: 'plan',
          target_id: 'p-free',
          before: { name: 'Free', entitlements: { routes: 100 } },
          after: { name: 'Free', entitlements: { routes: 50 } },
          reason: null,
        }),
      ])
    );
    await open('p-free');
    expect(await screen.findByText('routes: 100 to 50')).toBeInTheDocument();
    expect(mocked.audit).toHaveBeenCalledWith(expect.objectContaining({ target_type: 'plan', target_id: 'p-free' }));
  });

  it('shows the error for an unknown plan', async () => {
    mocked.plan.mockRejectedValue(refused(404, 'Plan not found'));
    renderAt('/plans/nope');
    expect(await screen.findByRole('alert')).toHaveTextContent('Plan not found');
  });
});
