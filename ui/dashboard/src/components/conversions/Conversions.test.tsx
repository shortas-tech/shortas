import type { Mock, Mocked } from 'vitest';
import { render, screen, fireEvent, waitFor, within } from '@testing-library/react';
import { MemoryRouter, Route, Routes, useLocation, useNavigate } from 'react-router-dom';
import Conversions from './Conversions';
import { refundSnippet, scriptSnippet, serverSnippet, stepSnippet } from './snippets';
import { validate } from './validation';
import { apiService, ConversionDto, ConversionLogItem } from '../../services/api';

vi.mock('../../services/api', () => ({
  apiService: {
    conversions: {
      list: vi.fn(),
      get: vi.fn(),
      create: vi.fn(),
      update: vi.fn(),
      changeStatus: vi.fn(),
      rotateSecret: vi.fn(),
      domains: vi.fn(),
      events: vi.fn(),
      sendTestEvent: vi.fn(),
      stats: vi.fn(),
    },
    routes: { list: vi.fn() },
  },
}));

const mockShowConfirm = vi.fn();
const mockShowToast = vi.fn();
vi.mock('../../contexts/AlertContext', () => ({
  useAlert: () => ({ showToast: mockShowToast, showConfirm: mockShowConfirm }),
}));

let mockRole: string;
let mockWorkspaces: any[] | null;
let mockEntitlements: any = null;
vi.mock('../../contexts/WorkspaceContext', () => ({
  useWorkspace: () => ({
    workspaces: mockWorkspaces ?? [{ id: 'w1', name: 'W', user_role: mockRole }],
    loading: false,
    currentWorkspaceId: 'w1',
    entitlements: mockEntitlements,
    plan: null,
  }),
}));

const ownerPlan = (conversions: boolean, suspended = false) => ({
  workspace_id: 'w1',
  entitlements: { plan_key: 'x', values: { conversions, custom_domains: 1, workspaces: 1, workspace_members: 2 } },
  suspended,
  member_usage: { used: 0, suspended: 0 },
});

const api = apiService.conversions as Mocked<typeof apiService.conversions>;
const SECRET = 'sk_abc_verysecret';

const conversion = (change: Partial<ConversionDto> = {}): ConversionDto => ({
  id: 'c1',
  workspace_id: 'w1',
  name: 'Purchase',
  status: 'Draft',
  version: 3,
  public_key: 'pk_abc',
  archived_steps: [],
  created_at: '',
  updated_at: '',
  currency: 'EUR',
  window_days: 30,
  counting: 'Every',
  domain_id: 'd1',
  allowed_origins: [],
  server_values_only: false,
  steps: [
    { key: 'cart', name: 'Cart' },
    { key: 'sale', name: 'Sale', default_value: '5' },
  ],
  route_ids: null,
  ...change,
});

function Path() {
  return <div data-testid="path">{useLocation().pathname}</div>;
}

function Back() {
  const navigate = useNavigate();
  return <a href="#back" onClick={(e) => { e.preventDefault(); navigate(-1); }}>Back</a>;
}

// Mounted like App does, under a splat route.
function open(path: string) {
  return render(
    <MemoryRouter initialEntries={[path]}>
      <Routes>
        <Route path="/conversions/*" element={<Conversions />} />
      </Routes>
      <Path />
      <Back />
    </MemoryRouter>
  );
}

const path = () => screen.getByTestId('path').textContent;
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const type = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });

beforeEach(() => {
  vi.resetAllMocks();
  mockRole = 'Admin';
  mockWorkspaces = null;
  mockEntitlements = null;
  mockShowConfirm.mockResolvedValue(true);
  api.list.mockResolvedValue([conversion()]);
  api.get.mockResolvedValue(conversion());
  api.domains.mockResolvedValue([{ id: 'd1', name: 'go.example.com', is_shared: false, verified: true }]);
  api.events.mockResolvedValue({ items: [], has_more: false });
  // Analytics is tested on its own; here it only needs to stay loading.
  api.stats.mockReturnValue(new Promise(() => {}) as any);
  (apiService.routes.list as Mock).mockResolvedValue({
    data: [{ id: 'r1', link: 'promo', domain: { name: 'go.example.com' } }],
    pagination: { page: 1, page_size: 50, total_count: 1, total_pages: 1 },
  });
});

describe('list', () => {
  it('shows conversions and the actions their status allows', async () => {
    api.list.mockResolvedValue([
      conversion({ id: 'a', name: 'A', status: 'Draft' }),
      conversion({ id: 'b', name: 'B', status: 'Active', route_ids: ['r1', 'r2'] }),
      conversion({ id: 'c', name: 'C', status: 'Paused' }),
      conversion({ id: 'd', name: 'D', status: 'Archived' }),
    ]);
    open('/conversions');
    const actions = (name: string) =>
      within(screen.getByText(name).closest('tr')!)
        .queryAllByRole('button')
        .map((b) => b.textContent || b.getAttribute('aria-label'));
    await screen.findByText('A');
    expect(actions('A')).toEqual(['Activate', 'Actions for A']);
    expect(actions('B')).toEqual(['Pause', 'Actions for B']);
    expect(actions('C')).toEqual(['Activate', 'Actions for C']);
    expect(actions('D')).toEqual([]);
    expect(screen.getAllByText('Cart → Sale')).toHaveLength(4);
  });

  it('activates after warning about destination URLs', async () => {
    api.changeStatus.mockResolvedValue(conversion({ status: 'Activating' }));
    open('/conversions');
    fireEvent.click(await screen.findByRole('button', { name: 'Activate' }));
    expect(await screen.findByText('Activating')).toBeInTheDocument();
    expect(mockShowConfirm.mock.calls[0][0]).toContain('shortas_cid');
    expect(api.changeStatus).toHaveBeenCalledWith('w1', 'c1', 'activate');
  });

  it('does nothing when the confirmation is declined', async () => {
    mockShowConfirm.mockResolvedValue(false);
    open('/conversions');
    fireEvent.click(await screen.findByRole('button', { name: 'Actions for Purchase' }));
    const items = screen.getAllByRole('menuitem');
    expect(items.map((i) => i.textContent)).toEqual(['Archive']);
    fireEvent.click(items[0]);
    await waitFor(() => expect(mockShowConfirm).toHaveBeenCalledWith(expect.any(String), 'Archive conversion', expect.anything()));
    expect(api.changeStatus).not.toHaveBeenCalled();
  });

  it('states why activation was refused', async () => {
    api.changeStatus.mockRejectedValue({ response: { status: 422, data: { message: 'The short domain is not verified' } } });
    open('/conversions');
    fireEvent.click(await screen.findByRole('button', { name: 'Activate' }));
    await waitFor(() => expect(mockShowToast).toHaveBeenCalledWith('The short domain is not verified', 'error'));
  });

  it('refreshes until an activating conversion is active', async () => {
    vi.useFakeTimers();
    try {
      api.list.mockResolvedValueOnce([conversion({ status: 'Activating' })]);
      api.list.mockResolvedValue([conversion({ status: 'Active' })]);
      open('/conversions');
      await screen.findByText('Activating');
      vi.advanceTimersByTime(4000);
      expect(await screen.findByText('Active')).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  const links = (name: string) =>
    within(screen.getAllByRole('row').find((r) => within(r).queryByRole('link', { name }))!)
      .getAllByRole('link')
      .filter((l) => l.textContent !== name)
      .map((l) => [l.textContent, l.getAttribute('href')]);

  it('offers Install and the lifecycle actions in each row, and opens a conversion from its name', async () => {
    api.list.mockResolvedValue([
      conversion({ id: 'a', name: 'A', status: 'Active' }),
      conversion({ id: 'd', name: 'D', status: 'Archived' }),
    ]);
    open('/conversions');
    await screen.findByText('A');
    expect(links('A')).toEqual([['Install', '/conversions/a/install']]);
    expect(links('D')).toEqual([['Install', '/conversions/d/install']]);
    const rowA = screen.getByText('A').closest('tr')!;
    expect(within(rowA).getAllByRole('button').map((b) => b.textContent || b.getAttribute('aria-label'))).toEqual(['Pause', 'Actions for A']);
    for (const gone of ['Stats', 'Events', 'Edit']) expect(screen.queryByText(gone)).toBeNull();
    api.get.mockResolvedValue(conversion({ id: 'a', name: 'A', status: 'Active' }));
    fireEvent.click(screen.getByRole('link', { name: 'A' }));
    expect(await screen.findByRole('tab', { name: 'Analytics' })).toHaveAttribute('aria-selected', 'true');
    expect(screen.getByRole('link', { name: 'Edit' })).toHaveAttribute('href', '/conversions/a/edit');
  });

  it('opens a draft from its name on Install', async () => {
    api.list.mockResolvedValue([conversion({ id: 'a', name: 'A', status: 'Draft' })]);
    api.get.mockResolvedValue(conversion({ id: 'a', name: 'A', status: 'Draft' }));
    open('/conversions');
    fireEvent.click(await screen.findByRole('link', { name: 'A' }));
    expect(await screen.findByRole('tab', { name: 'Install' })).toHaveAttribute('aria-selected', 'true');
  });

  it('lets Members look but not change', async () => {
    mockRole = 'Member';
    open('/conversions');
    expect(await screen.findByText('Purchase')).toBeInTheDocument();
    expect(screen.queryByRole('button')).toBeNull();
    expect(screen.queryByText('New Conversion')).toBeNull();
    expect(screen.queryByText('Edit')).toBeNull();
    expect(links('Purchase').map(([label]) => label)).toEqual(['Install']);
  });

  it.each(['/conversions/new', '/conversions/c1/edit'])('sends Members away from %s', async (url) => {
    mockRole = 'Member';
    open(url);
    await waitFor(() => expect(path()).toBe('/conversions'));
    await screen.findByText('Purchase');
  });

  it('reports a failure, and asks for a workspace when there is none', async () => {
    api.list.mockRejectedValue(new Error('x'));
    vi.spyOn(console, 'error').mockImplementation(() => {});
    const { unmount } = open('/conversions');
    expect(await screen.findByText('Failed to load conversions.')).toBeInTheDocument();
    unmount();
    mockWorkspaces = [];
    open('/conversions');
    expect(screen.getByText('No workspace')).toBeInTheDocument();
  });
});

describe('editor', () => {
  it('names invalid fields and sends nothing', async () => {
    open('/conversions/new');
    await screen.findByText('New conversion');
    type('Attribution window (days)', '91');
    type('Currency', 'E');
    type('Step 1 key', 'Bad Key');
    type('Step 1 default value', '1.23456');
    type('Allowed origins, one per line', 'https://shop.example/path');
    fireEvent.click(button('Create'));
    expect(screen.getAllByRole('alert').map((a) => a.textContent)).toEqual([
      'Enter a name of up to 100 characters',
      'Enter a currency code, such as EUR',
      'Enter 1 to 90 days',
      'Enter a name',
      'Use a-z, 0-9, - and _',
      'Enter a number with up to 4 decimals',
      'Enter up to 20 origins such as https://shop.example, without a path',
    ]);
    expect(api.create).not.toHaveBeenCalled();
  });

  it('validates what the API validates', () => {
    const base = conversion();
    const fields = (change: Partial<ConversionDto>) => Object.keys(validate({ ...base, ...change }));
    expect(fields({})).toEqual([]);
    expect(fields({ name: ' ' })).toEqual(['name']);
    expect(fields({ steps: [] })).toEqual(['steps']);
    expect(fields({ steps: Array.from({ length: 21 }, (_, i) => ({ key: `k${i}`, name: 'n' })) })).toEqual(['steps']);
    expect(fields({ steps: [{ key: 'a', name: 'A' }, { key: 'a', name: 'B' }] })).toEqual(['steps[1].key']);
    expect(fields({ window_days: 0 })).toEqual(['window_days']);
    expect(fields({ window_days: 1.5 })).toEqual(['window_days']);
    expect(fields({ window_days: NaN })).toEqual(['window_days']);
    expect(fields({ route_ids: [] })).toEqual(['route_ids']);
    expect(fields({ allowed_origins: ['ftp://a.example'] })).toEqual(['allowed_origins']);
    expect(fields({ allowed_origins: ['http://localhost:3000'] })).toEqual([]);
    expect(fields({ steps: [{ key: 'a', name: 'A', default_value: '-1' }] })).toEqual(['steps[0].default_value']);
  });

  it('creates with ordered steps and a route filter, then shows the secret once', async () => {
    api.create.mockResolvedValue({ ...conversion(), secret_key: SECRET });
    open('/conversions/new');
    await screen.findByText('New conversion');
    type('Name', ' Purchase ');
    type('Step 1 name', 'Sale');
    type('Step 1 key', 'sale');
    type('Step 1 default value', '5.25');
    fireEvent.click(button('Add step'));
    type('Step 2 name', 'Cart');
    type('Step 2 key', 'cart');
    fireEvent.click(button('Move step 2 up'));
    fireEvent.click(screen.getByLabelText('Only chosen routes'));
    fireEvent.click(await screen.findByLabelText('go.example.com/promo'));
    type('Allowed origins, one per line', 'https://shop.example\n\n');
    fireEvent.click(button('Create'));

    expect(await screen.findByText(SECRET)).toBeInTheDocument();
    expect(api.create).toHaveBeenCalledWith('w1', {
      name: 'Purchase',
      currency: 'EUR',
      window_days: 30,
      counting: 'OncePerClick',
      domain_id: null,
      allowed_origins: ['https://shop.example'],
      server_values_only: false,
      steps: [{ key: 'cart', name: 'Cart' }, { key: 'sale', name: 'Sale', default_value: '5.25' }],
      route_ids: ['r1'],
    });
    fireEvent.click(button('I have copied it'));
    await waitFor(() => expect(path()).toBe('/conversions/c1'));
    await screen.findByText('1. Script');
    expect(document.body.textContent).not.toContain(SECRET);
  });

  it('accepts values only from servers when that switch is on', async () => {
    api.create.mockResolvedValue({ ...conversion(), secret_key: SECRET });
    open('/conversions/new');
    await screen.findByText('New conversion');
    type('Name', 'Purchase');
    type('Step 1 name', 'Sale');
    type('Step 1 key', 'sale');
    const toggle = screen.getByRole('switch', { name: 'Accept values only from servers' });
    expect(toggle).not.toBeChecked();
    fireEvent.click(toggle);
    expect(toggle).toBeChecked();
    fireEvent.click(button('Create'));
    await waitFor(() => expect(api.create).toHaveBeenCalled());
    expect(api.create.mock.calls[0][1].server_values_only).toBe(true);
  });

  it('keeps saved keys, sends the edited version and chooses a domain', async () => {
    api.get.mockResolvedValue(conversion({ domain_id: null }));
    api.update.mockResolvedValue(conversion());
    open('/conversions/c1/edit');
    expect(await screen.findByLabelText('Step 1 key')).toBeDisabled();
    fireEvent.click(button('Add step'));
    expect(screen.getByLabelText('Step 3 key')).toBeEnabled();
    fireEvent.click(button('Remove step 3'));
    fireEvent.click(button(/Choose later/));
    fireEvent.click(await screen.findByText('go.example.com'));
    fireEvent.click(button('Save'));
    await waitFor(() => expect(path()).toBe('/conversions/c1'));
    const [workspace, id, version, input] = api.update.mock.calls[0];
    expect([workspace, id, version]).toEqual(['w1', 'c1', 3]);
    expect(input).toMatchObject({ domain_id: 'd1', route_ids: null });
    expect(input.steps).toEqual([{ key: 'cart', name: 'Cart' }, { key: 'sale', name: 'Sale', default_value: '5' }]);
    await screen.findByText('1. Script');
  });

  it('shows the fields and conflicts the API reports', async () => {
    api.update.mockRejectedValueOnce({
      response: { status: 400, data: { message: 'Invalid fields: currency', details: 'currency' } },
    });
    open('/conversions/c1/edit');
    fireEvent.click(await screen.findByRole('button', { name: 'Save' }));
    expect(await screen.findByText('Invalid value')).toBeInTheDocument();
    api.update.mockRejectedValueOnce({ response: { status: 409, data: { message: 'Changed by someone else' } } });
    fireEvent.click(button('Save'));
    await waitFor(() => expect(mockShowToast).toHaveBeenCalledWith('Changed by someone else', 'error'));
    expect(path()).toBe('/conversions/c1/edit');
  });

  it('does not edit archived conversions', async () => {
    api.get.mockResolvedValue(conversion({ status: 'Archived' }));
    open('/conversions/c1/edit');
    expect(await screen.findByText('An archived conversion cannot be changed.')).toBeInTheDocument();
  });
});

describe('install view', () => {
  it('uses the domain and public key, and no snippet contains the secret', async () => {
    api.rotateSecret.mockResolvedValue({ ...conversion({ version: 4 }), secret_key: SECRET });
    open('/conversions/c1');
    await waitFor(() => expect(screen.getByLabelText('script').textContent).toContain(
      'https://go.example.com/.well-known/shortas/c/pk_abc.js'
    ));
    expect(screen.getByLabelText('step calls').textContent).toContain('shortas.track("pk_abc", "cart");');

    fireEvent.click(button('Rotate secret key'));
    expect(await screen.findByText(SECRET)).toBeInTheDocument();
    // Also while the new key is on the screen.
    for (const label of ['script', 'step calls', 'server request', 'refund request']) {
      const code = screen.getByLabelText(label).textContent!;
      expect(code).not.toContain(SECRET);
      expect(code).not.toContain('sk_');
    }
    fireEvent.click(button('I have copied it'));
    expect(document.body.textContent).not.toContain(SECRET);
    expect(JSON.stringify({ ...localStorage, ...sessionStorage })).not.toContain(SECRET);
  });

  it('never puts a secret in a snippet, whatever it is given', () => {
    const withSecret = { ...conversion(), secret_key: SECRET } as ConversionDto;
    for (const code of [
      scriptSnippet(withSecret, 'go.example.com'),
      stepSnippet(withSecret),
      serverSnippet(withSecret, 'go.example.com'),
      refundSnippet(withSecret, 'go.example.com'),
    ]) {
      expect(code).not.toContain(SECRET);
    }
    expect(stepSnippet(conversion({ server_values_only: true }))).not.toContain('value:');
  });

  it('sends a test event and shows the log', async () => {
    api.sendTestEvent.mockResolvedValue();
    open('/conversions/c1');
    await screen.findByText('1. Script');
    await waitFor(() => expect(button('Send test event')).toBeEnabled());
    fireEvent.click(button('Send test event'));
    expect(await screen.findByText('No events yet')).toBeInTheDocument();
    expect(path()).toBe('/conversions/c1/events');
    expect(api.sendTestEvent).toHaveBeenCalledWith('go.example.com', 'pk_abc', 'cart');
  });

  it('sends tests whatever origins are allowed', async () => {
    api.get.mockResolvedValue(conversion({ allowed_origins: ['https://shop.example'] }));
    api.sendTestEvent.mockResolvedValue();
    open('/conversions/c1');
    await waitFor(() => expect(button('Send test event')).toBeEnabled());
    expect(screen.queryByText(/allowed origins|other origins/)).toBeNull();
    fireEvent.click(button('Send test event'));
    await waitFor(() => expect(api.sendTestEvent).toHaveBeenCalled());
  });

  it('asks for a domain, and Members cannot rotate', async () => {
    mockRole = 'Member';
    api.get.mockResolvedValue(conversion({ domain_id: null }));
    open('/conversions/c1');
    expect(await screen.findByText(/Choose a short domain/)).toBeInTheDocument();
    expect(button('Send test event')).toBeDisabled();
    for (const name of ['Rotate secret key', 'Activate', 'Archive']) {
      expect(screen.queryByRole('button', { name })).toBeNull();
    }
  });
});

describe('detail tabs', () => {
  const selected = () => screen.getAllByRole('tab').find((t) => t.getAttribute('aria-selected') === 'true')?.textContent;

  it.each([
    ['analytics', 'Analytics'],
    ['install', 'Install'],
    ['events', 'Events'],
  ])('/conversions/c1/%s opens on %s', async (tab, label) => {
    open(`/conversions/c1/${tab}`);
    await screen.findAllByRole('tab');
    expect(selected()).toBe(label);
  });

  it('opens a draft on Install and any other conversion on Analytics', async () => {
    const { unmount } = open('/conversions/c1');
    await screen.findAllByRole('tab');
    expect(selected()).toBe('Install');
    unmount();
    api.get.mockResolvedValue(conversion({ status: 'Active' }));
    open('/conversions/c1');
    await screen.findAllByRole('tab');
    expect(selected()).toBe('Analytics');
  });

  it('sends an unknown tab to the conversion', async () => {
    open('/conversions/c1/nope');
    await waitFor(() => expect(path()).toBe('/conversions/c1'));
    await screen.findAllByRole('tab');
  });

  it('puts the tab in the URL, so Back returns to the previous one', async () => {
    api.get.mockResolvedValue(conversion({ status: 'Active' }));
    open('/conversions/c1');
    fireEvent.click(await screen.findByRole('tab', { name: 'Install' }));
    expect(path()).toBe('/conversions/c1/install');
    expect(selected()).toBe('Install');
    fireEvent.click(screen.getByRole('tab', { name: 'Events' }));
    expect(path()).toBe('/conversions/c1/events');
    fireEvent.click(screen.getByText('Back'));
    expect(path()).toBe('/conversions/c1/install');
    expect(selected()).toBe('Install');
    fireEvent.click(screen.getByText('Back'));
    expect(path()).toBe('/conversions/c1');
    expect(selected()).toBe('Analytics');
    expect(api.get).toHaveBeenCalledTimes(1);
  });
});

describe('event log', () => {
  const item = (id: string, change: Partial<ConversionLogItem>): ConversionLogItem => ({
    id,
    kind: 'event',
    status: 'attributed',
    reason: '',
    field: '',
    source: 'browser',
    test: false,
    step: 'sale',
    event_id: id,
    external_id: id,
    refund_id: '',
    click_id: '',
    route_id: '',
    value: '49.5',
    applied: null,
    currency: 'EUR',
    occurred_at: '2026-11-25T19:00:00Z',
    received_at: '2026-11-25T19:00:00Z',
    ...change,
  });
  const row = (id: string) => screen.getByText(id).closest('tr')!.textContent;

  async function openLog() {
    open('/conversions/c1');
    fireEvent.click(await screen.findByRole('tab', { name: 'Events' }));
  }

  it('shows attributed, unattributed, rejected, pending, refunded and test rows', async () => {
    api.events.mockResolvedValue({
      has_more: false,
      items: [
        item('ev1', {}),
        item('ev2', { status: 'unattributed', reason: 'no_click_id', source: 'server' }),
        item('ev3', { status: 'rejected', reason: 'origin_not_allowed' }),
        item('ev4', { status: 'rejected', reason: 'invalid', field: 'value', value: null }),
        item('ev5', { status: 'pending' }),
        item('ev6', { status: 'unattributed', reason: 'no_click_id', test: true }),
        item('ev7', { kind: 'refund', status: 'invalid', reason: 'exceeds_original', value: '40', applied: '29.5' }),
        item('ev8', { status: 'rejected', reason: 'something_new' }),
      ],
    });
    await openLog();
    await screen.findByText('ev1');
    expect(row('ev1')).toMatch(/SaleAttributed49.5 EURbrowser/);
    expect(row('ev2')).toMatch(/UnattributedNo click ID49.5 EURserver/);
    expect(row('ev3')).toContain('RejectedOrigin is not allowed');
    expect(row('ev4')).toContain('RejectedInvalid value');
    expect(row('ev5')).toContain('PendingWaiting for its click');
    expect(row('ev6')).toContain('UnattributedTest');
    expect(row('ev1')).not.toContain('Test');
    expect(row('ev7')).toContain('RefundInvalidMore than was left to refund-40 EUR (29.5 applied)');
    expect(row('ev8')).toContain('something_new');
  });

  it('loads more without repeating rows', async () => {
    api.events.mockResolvedValueOnce({ has_more: true, items: [item('ev1', {}), item('ev2', {})] });
    await openLog();
    await screen.findByText('ev2');
    api.events.mockResolvedValueOnce({ has_more: false, items: [item('ev2', {}), item('ev3', {})] });
    fireEvent.click(button('Load more'));
    await screen.findByText('ev3');
    expect(api.events).toHaveBeenLastCalledWith('w1', 'c1', 50, 2);
    expect(screen.getAllByText(/^ev/)).toHaveLength(3);
    expect(screen.queryByText('Load more')).toBeNull();
  });

  it('reports a failure', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    api.events.mockRejectedValue(new Error('x'));
    await openLog();
    expect(await screen.findByText('Failed to load events.')).toBeInTheDocument();
  });
});

describe('plan', () => {
  it('locks creating and activating when the Owner\'s plan lacks conversions', async () => {
    mockEntitlements = ownerPlan(false);
    api.list.mockResolvedValue([conversion({ status: 'Active', suspended_by_plan: true })]);
    open('/conversions');
    await screen.findByText('Purchase');
    expect(screen.getByRole('note')).toHaveTextContent(/not included in this workspace Owner's plan/);
    // An Admin isn't sent to their own plan: only the Owner's plan matters here.
    expect(screen.queryByRole('link', { name: 'Upgrade your plan' })).toBeNull();
    expect(screen.getByRole('note')).toHaveTextContent('Only the workspace Owner can upgrade their plan.');
    expect(screen.queryByText('New Conversion')).toBeNull();
    expect(screen.getByText('Suspended by plan')).toBeInTheDocument();
    expect(button('Pause')).toBeInTheDocument(); // still manageable
  });

  it('links the Owner to their plan when it lacks conversions', async () => {
    mockRole = 'Owner';
    mockEntitlements = ownerPlan(false);
    open('/conversions');
    await screen.findByText('Purchase');
    expect(screen.getByRole('link', { name: 'Upgrade your plan' })).toHaveAttribute('href', '/settings#plan');
  });

  it('hides activate on a draft when not entitled, and unlocks when entitled', async () => {
    mockEntitlements = ownerPlan(false);
    const { unmount } = open('/conversions');
    await screen.findByText('Purchase');
    expect(screen.queryByRole('button', { name: 'Activate' })).toBeNull();
    unmount();

    mockEntitlements = ownerPlan(true);
    open('/conversions');
    await screen.findByText('Purchase');
    expect(screen.queryByRole('note')).toBeNull();
    expect(screen.getByText('New Conversion')).toBeInTheDocument();
    expect(button('Activate')).toBeInTheDocument();
  });

  it('sends a direct visit to the new conversion page back when not entitled', async () => {
    mockEntitlements = ownerPlan(false);
    open('/conversions/new');
    await waitFor(() => expect(path()).toBe('/conversions'));
  });

  it('is read-only in a workspace the Owner\'s plan suspended', async () => {
    mockEntitlements = ownerPlan(true, true);
    open('/conversions');
    await screen.findByText('Purchase');
    expect(screen.getByRole('note')).toHaveTextContent(/read-only/);
    expect(screen.queryByText('New Conversion')).toBeNull();
    expect(screen.queryByRole('button', { name: 'Archive' })).toBeNull();
  });
});

describe('conversion analytics over the click limit', () => {
  it('pauses analytics and the event log but keeps Install', async () => {
    api.get.mockResolvedValue(conversion({ status: 'Active' }));
    const plan = ownerPlan(true);
    mockEntitlements = {
      ...plan,
      entitlements: { ...plan.entitlements, values: { ...plan.entitlements.values, monthly_clicks: 10 } },
      click_usage: { used: 11, resets_at: '2027-01-01T00:00:00Z' },
    };
    open('/conversions/c1/analytics');
    expect(await screen.findByTestId('analytics-paused')).toHaveTextContent(/11 clicks this month, more than the 10/);
    expect(api.stats).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole('tab', { name: 'Events' }));
    expect(screen.getByTestId('analytics-paused')).toBeInTheDocument();
    expect(api.events).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole('tab', { name: 'Install' }));
    expect(await screen.findByText('1. Script')).toBeInTheDocument();
    expect(screen.queryByTestId('analytics-paused')).toBeNull();
  });
});
