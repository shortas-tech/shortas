import type { Mock } from 'vitest';
import { render, screen, fireEvent, waitFor, act, within } from '@testing-library/react';
import { MemoryRouter, useLocation } from 'react-router-dom';
import RoutesPage, { LAYOUT_STORAGE_KEY, parseCompare, parseRoutesPath, routePath } from './RoutesPage';
import { apiService } from '../../services/api';

// The conversions covering the shown route; set per test.
let mockRouteConversions: any[] = [];

vi.mock('../../services/api', () => ({
  apiService: {
    routes: {
      list: vi.fn(),
      get: vi.fn(),
      create: vi.fn(),
      update: vi.fn(),
      delete: vi.fn(),
      move: vi.fn(),
    },
    domains: {
      list: vi.fn(),
      listShared: vi.fn(),
    },
    plans: {
      swapRoute: vi.fn(),
    },
    conversions: {
      routeSummary: () => Promise.resolve(mockRouteConversions),
    },
    clickstream: {
      getRouteClicks: vi.fn(),
      getDailyStats: vi.fn(),
      getGeographicStats: vi.fn(),
      getDeviceStats: vi.fn(),
      getBrowserStats: vi.fn(),
      getSummaryStats: vi.fn(),
      getActivityStats: vi.fn(),
      getSourcesStats: vi.fn(),
      getTopDestinations: vi.fn(),
      getVariantsStats: vi.fn(),
    },
  },
}));

// The workspace chosen in the form.
let mockFormWorkspace = 'ws1';

const mockShowConfirm = vi.fn();
const mockShowToast = vi.fn();
vi.mock('../../contexts/AlertContext', () => ({
  useAlert: () => ({ showToast: mockShowToast, showConfirm: mockShowConfirm }),
}));

let mockWorkspaceState: any = { workspaces: [], currentWorkspaceId: 'ws1' };
vi.mock('../../contexts/WorkspaceContext', () => ({
  useWorkspace: () => mockWorkspaceState,
}));

vi.mock('../../config/runtimeEnv', () => ({
  getRouteImagesBaseUrl: () => 'http://images.test',
}));

vi.mock('../RouteForm', () => ({
  __esModule: true,
  default: ({ route, onSave, onCancel }: any) => (
    <div data-testid="route-form" data-route-id={route?.id ?? ''}>
      <button onClick={() => onSave({ link: 'saved' }, route?.properties?.workspace_id ?? mockFormWorkspace)}>Save form</button>
      <button onClick={onCancel}>Cancel form</button>
    </div>
  ),
}));

vi.mock('../QRCodeDesigner', () => ({
  __esModule: true,
  default: ({ url }: { url: string }) => <div data-testid="qr-designer">{url}</div>,
}));

vi.mock('../WorldMap', () => ({
  __esModule: true,
  default: () => <div data-testid="world-map" />,
}));

vi.mock('recharts', async () => {
  const actual = await vi.importActual<typeof import('recharts')>('recharts');
  return { ...actual, ResponsiveContainer: () => null };
});

const mockedApi = apiService as unknown as {
  routes: Record<string, Mock>;
  domains: Record<string, Mock>;
  clickstream: Record<string, Mock>;
  plans: Record<string, Mock>;
};

const makeRoute = (id: string, link: string): any => ({
  id,
  switch: 'main',
  link,
  dest: `https://example.com/${link}`,
  dest_format: 'Http',
  code: 0,
  ttl: 0,
  status: 'Active',
  terminal: 'External',
  domain: { id: 'd1', name: 'sho.rt', owner_id: 'o1', verification_status: 'Verified', verification_reason: '' },
  properties: { route_id: id, owner_id: 'o1', domain_id: 'd1', scripts: [], tags: [], custom: {}, opengraph: false, allow_debug: false },
});

const listedRoute = makeRoute('r1', 'first');
const unlistedRoute = makeRoute('r9', 'deep-linked');

function LocationProbe() {
  const location = useLocation();
  return (
    <>
      <div data-testid="current-path">{location.pathname}</div>
      <div data-testid="current-search">{location.search}</div>
    </>
  );
}

const currentPath = () => screen.getByTestId('current-path').textContent;
const currentSearch = () => screen.getByTestId('current-search').textContent;

function renderAt(path: string) {
  return render(
    <MemoryRouter initialEntries={[path]}>
      <RoutesPage />
      <LocationProbe />
    </MemoryRouter>
  );
}

const pageRoot = (container: HTMLElement) =>
  container.querySelector('.routes-page') as HTMLElement;

beforeEach(() => {
  vi.clearAllMocks();
  localStorage.clear();
  mockWorkspaceState = { workspaces: [], currentWorkspaceId: 'ws1' };
  mockRouteConversions = [];
  mockFormWorkspace = 'ws1';
  mockedApi.routes.list.mockResolvedValue({ data: [listedRoute] });
  mockedApi.routes.get.mockRejectedValue(new Error('not found'));
  mockedApi.domains.list.mockResolvedValue({ data: [] });
  mockedApi.domains.listShared.mockResolvedValue([]);
  Object.values(mockedApi.clickstream).forEach((fn) => fn.mockResolvedValue([]));
  mockedApi.clickstream.getRouteClicks.mockResolvedValue({});
  mockedApi.clickstream.getSummaryStats.mockResolvedValue(summary(0));
  mockedApi.clickstream.getSourcesStats.mockResolvedValue(
    { sources: [], recorded_clicks: 0, not_recorded: 0, recorded_since: null }
  );
});

/** Period totals with `clicks` clicks, each its own session and visitor. */
const summary = (clicks: number) => ({
  total_clicks: clicks, unique_clicks: clicks, bot_clicks: 0, human_clicks: clicks, visitors: clicks,
});

describe('parseRoutesPath', () => {
  it.each([
    ['/routes', { view: 'list', routeId: null }],
    ['/routes/', { view: 'list', routeId: null }],
    ['/routes/new', { view: 'new', routeId: null }],
    ['/routes/abc', { view: 'detail', routeId: 'abc' }],
    ['/routes/abc/edit', { view: 'edit', routeId: 'abc' }],
    ['/routes/abc/qr', { view: 'qr', routeId: 'abc' }],
  ])('maps %s', (path, expected) => {
    expect(parseRoutesPath(path)).toEqual(expected);
  });

  it('rejects unknown sub-paths', () => {
    expect(parseRoutesPath('/routes/abc/nope')).toBeNull();
    expect(parseRoutesPath('/routes/a/b/c')).toBeNull();
  });

  it('builds paths that round-trip', () => {
    expect(parseRoutesPath(routePath('a b', 'edit'))).toEqual({ view: 'edit', routeId: 'a b' });
  });
});

describe('parseCompare and compare paths', () => {
  const split = (path: string) => {
    const [pathname, search = ''] = path.split('?');
    return { pathname, search: search ? `?${search}` : '' };
  };

  it('round-trips the compared ids, in order, through routePath', () => {
    const path = routePath('b', 'edit', ['b', 'a', 'c']);
    expect(path).toBe('/routes/b/edit?compare=b,a,c');
    const { pathname, search } = split(path);
    expect(parseRoutesPath(pathname)).toEqual({ view: 'edit', routeId: 'b' });
    expect(parseCompare(search)).toEqual(['b', 'a', 'c']);
  });

  it('encodes ids with commas and spaces', () => {
    const ids = ['a,b', 'c d'];
    expect(parseCompare(split(routePath('a,b', undefined, ids)).search)).toEqual(ids);
  });

  it('drops duplicates', () => {
    expect(parseCompare('?compare=a,b,a,,b,c')).toEqual(['a', 'b', 'c']);
  });

  it('is null without the parameter or with fewer than two routes', () => {
    expect(parseCompare('')).toBeNull();
    expect(parseCompare('?other=1')).toBeNull();
    expect(parseCompare('?compare=a')).toBeNull();
    expect(parseCompare('?compare=a,a')).toBeNull();
  });

  it('adds no parameter for fewer than two routes', () => {
    expect(routePath('a', undefined, ['a'])).toBe('/routes/a');
    expect(routePath('a', undefined, null)).toBe('/routes/a');
  });
});

describe('RoutesPage URL views', () => {
  it('shows the route cards without a detail pane or rail at /routes', async () => {
    const { container } = renderAt('/routes');
    expect(await screen.findByRole('list', { name: 'Routes' })).toBeInTheDocument();
    expect(screen.queryByRole('table')).toBeNull();
    expect(await screen.findByText('first')).toBeInTheDocument();
    expect(pageRoot(container)).not.toHaveClass('has-detail');
    expect(screen.queryByTestId('routes-rail')).toBeNull();
  });

  it.each(['/routes', '/routes/r1', '/routes/r1?compare=r1,r2', '/routes/new', '/routes/r1/edit', '/routes/r1/qr'])(
    'leaves the footer to the app layout, after the content, on %s',
    async (path) => {
      renderAt(path);
      await waitFor(() => expect(mockedApi.routes.list).toHaveBeenCalled());
      expect(screen.queryByRole('contentinfo')).toBeNull();
    }
  );

  it('remembers the grid layout once chosen', async () => {
    const first = renderAt('/routes');
    expect(await screen.findByRole('list', { name: 'Routes' })).not.toHaveClass('rp-cards-grid');
    fireEvent.click(screen.getByRole('button', { name: 'Grid' }));
    expect(screen.getByRole('list', { name: 'Routes' })).toHaveClass('rp-cards-grid');
    expect(localStorage.getItem(LAYOUT_STORAGE_KEY)).toBe('grid');
    first.unmount();
    renderAt('/routes');
    expect(await screen.findByRole('list', { name: 'Routes' })).toHaveClass('rp-cards-grid');
  });

  it('opens the create form at /routes/new', async () => {
    const { container } = renderAt('/routes/new');
    const form = await screen.findByTestId('route-form');
    expect(form).toHaveAttribute('data-route-id', '');
    expect(pageRoot(container)).toHaveClass('has-detail');
  });

  it('shows analytics for a listed route at /routes/:id', async () => {
    const { container } = renderAt('/routes/r1');
    expect(await screen.findByRole('heading', { name: 'first' })).toBeInTheDocument();
    expect(pageRoot(container)).toHaveClass('has-detail');
    expect(mockedApi.routes.get).not.toHaveBeenCalled();
  });

  it('opens the edit form for the route at /routes/:id/edit', async () => {
    renderAt('/routes/r1/edit');
    expect(await screen.findByTestId('route-form')).toHaveAttribute('data-route-id', 'r1');
  });

  it('opens the QR designer at /routes/:id/qr', async () => {
    renderAt('/routes/r1/qr');
    expect(await screen.findByTestId('qr-designer')).toBeInTheDocument();
  });

  it('puts the same https address in the QR code as everywhere else', async () => {
    renderAt('/routes/r1/qr');
    expect(await screen.findByTestId('qr-designer')).toHaveTextContent(/^https:\/\/sho\.rt\/[^/]+$/);
  });

  it('fetches a deep-linked route that is not in the loaded list', async () => {
    mockedApi.routes.get.mockResolvedValue(unlistedRoute);
    renderAt('/routes/r9');
    expect(await screen.findByRole('heading', { name: 'deep-linked' })).toBeInTheDocument();
    expect(mockedApi.routes.get).toHaveBeenCalledWith('ws1', 'r9');
    expect(currentPath()).toBe('/routes/r9');
  });

  it('redirects to /routes when the route id is unknown', async () => {
    renderAt('/routes/missing');
    await waitFor(() => expect(currentPath()).toBe('/routes'));
  });

  it('redirects unknown sub-paths to /routes', async () => {
    renderAt('/routes/r1/bogus');
    await waitFor(() => expect(currentPath()).toBe('/routes'));
  });
});

describe('RoutesPage navigation', () => {
  it('navigates to /routes/:id when a route row is selected', async () => {
    renderAt('/routes');
    fireEvent.click(await screen.findByText('first'));
    expect(currentPath()).toBe('/routes/r1');
  });

  it('navigates to /routes/new from the New route button', async () => {
    renderAt('/routes');
    fireEvent.click(await screen.findByRole('button', { name: /new route/i }));
    expect(currentPath()).toBe('/routes/new');
  });

  it('navigates to the QR view from the row actions menu', async () => {
    renderAt('/routes');
    fireEvent.click(await screen.findByRole('button', { name: 'Actions for first' }));
    fireEvent.click(await screen.findByRole('menuitem', { name: 'QR Code' }));
    expect(currentPath()).toBe('/routes/r1/qr');
  });

  it('cancelling an edit returns to the route analytics', async () => {
    renderAt('/routes/r1/edit');
    fireEvent.click(await screen.findByText('Cancel form'));
    expect(currentPath()).toBe('/routes/r1');
  });

  it('Escape on the create form returns to the list', async () => {
    renderAt('/routes/new');
    await screen.findByTestId('route-form');
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(currentPath()).toBe('/routes');
  });

  it('Escape on the QR designer returns to the route analytics', async () => {
    renderAt('/routes/r1/qr');
    await screen.findByTestId('qr-designer');
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(currentPath()).toBe('/routes/r1');
  });

  it.each(['/routes/new', '/routes/r1', '/routes/r1/edit', '/routes/r1/qr'])(
    'the back-to-Routes control on %s returns to the list',
    async (path) => {
      const { container } = renderAt(path);
      fireEvent.click(await screen.findByRole('button', { name: 'Routes', hidden: true }));
      expect(currentPath()).toBe('/routes');
      expect(pageRoot(container)).not.toHaveClass('has-detail');
    }
  );

  it('does not render the back-to-Routes control on the list', async () => {
    renderAt('/routes');
    await screen.findByText('first');
    expect(screen.queryByRole('button', { name: 'Routes', hidden: true })).not.toBeInTheDocument();
  });

  it('Ctrl+N opens the create form', async () => {
    renderAt('/routes');
    await screen.findByText('first');
    fireEvent.keyDown(document, { key: 'n', ctrlKey: true });
    expect(currentPath()).toBe('/routes/new');
  });

  it('after saving an edit, shows that route', async () => {
    mockedApi.routes.update.mockResolvedValue(listedRoute);
    renderAt('/routes/r1/edit');
    fireEvent.click(await screen.findByText('Save form'));
    await waitFor(() => expect(currentPath()).toBe('/routes/r1'));
    expect(mockedApi.routes.update).toHaveBeenCalledWith('ws1', 'r1', { link: 'saved' });
  });

  it('after creating, shows the new route', async () => {
    const created = makeRoute('r2', 'saved');
    mockedApi.routes.create.mockResolvedValue(created);
    renderAt('/routes/new');
    mockedApi.routes.list.mockResolvedValue({ data: [listedRoute, created] });
    fireEvent.click(await screen.findByText('Save form'));
    await waitFor(() => expect(currentPath()).toBe('/routes/r2'));
  });

  it('does not leave a deep link when the workspace resolves initially', async () => {
    mockWorkspaceState = { workspaces: [], currentWorkspaceId: null };
    const { rerender } = renderAt('/routes/r1');
    await act(async () => {});
    expect(mockedApi.routes.list).not.toHaveBeenCalled();
    expect(mockedApi.routes.get).not.toHaveBeenCalled();
    mockWorkspaceState = { workspaces: [], currentWorkspaceId: 'ws1' };
    await act(async () => {
      rerender(
        <MemoryRouter initialEntries={['/routes/r1']}>
          <RoutesPage />
          <LocationProbe />
        </MemoryRouter>
      );
    });
    await screen.findByRole('heading', { name: 'first' });
    expect(currentPath()).toBe('/routes/r1');
  });

  it('returns to the list when the user switches workspace', async () => {
    const { rerender } = renderAt('/routes/r1');
    await screen.findByRole('heading', { name: 'first' });
    mockWorkspaceState = { workspaces: [], currentWorkspaceId: 'ws2' };
    await act(async () => {
      rerender(
        <MemoryRouter initialEntries={['/routes/r1']}>
          <RoutesPage />
          <LocationProbe />
        </MemoryRouter>
      );
    });
    await waitFor(() => expect(currentPath()).toBe('/routes'));
  });
});

describe('RoutesPage query state', () => {
  const lastListParams = () => mockedApi.routes.list.mock.calls[mockedApi.routes.list.mock.calls.length - 1][1];
  const manyRoutes = { data: [listedRoute], pagination: { page: 1, page_size: 50, total_count: 142, total_pages: 3 } };

  it('changing the filter after paging starts again from page 1', async () => {
    mockedApi.routes.list.mockResolvedValue(manyRoutes);
    renderAt('/routes');
    fireEvent.click(await screen.findByRole('button', { name: 'Page 3' }));
    await waitFor(() => expect(lastListParams().page).toBe(3));

    fireEvent.click(screen.getByRole('button', { name: /All statuses/ }));
    fireEvent.click(await screen.findByRole('button', { name: 'Blocked' }));
    await waitFor(() => expect(lastListParams()).toEqual(expect.objectContaining({ page: 1, status: 'Blocked' })));
  });

  it('switching workspace resets search, filter, sort and page', async () => {
    mockedApi.routes.list.mockResolvedValue(manyRoutes);
    const { rerender } = renderAt('/routes');
    fireEvent.click(await screen.findByRole('button', { name: 'Page 2' }));
    await waitFor(() => expect(lastListParams().page).toBe(2));

    mockWorkspaceState = { workspaces: [], currentWorkspaceId: 'ws2' };
    await act(async () => {
      rerender(
        <MemoryRouter initialEntries={['/routes']}>
          <RoutesPage />
          <LocationProbe />
        </MemoryRouter>
      );
    });
    await waitFor(() =>
      expect(mockedApi.routes.list).toHaveBeenLastCalledWith('ws2', { page: 1, page_size: 50, sort: 'created_desc' })
    );
  });

  it('keeps the table\'s query when returning from a route', async () => {
    mockedApi.routes.list.mockResolvedValue(manyRoutes);
    renderAt('/routes');
    fireEvent.click(await screen.findByRole('button', { name: 'Page 2' }));
    await waitFor(() => expect(lastListParams().page).toBe(2));
    fireEvent.click(await screen.findByText('first'));
    fireEvent.click(await screen.findByRole('button', { name: 'Routes', hidden: true }));
    expect(currentPath()).toBe('/routes');
    expect(await screen.findByRole('button', { name: 'Page 2' })).toHaveAttribute('aria-current', 'page');
  });
});

describe('RoutesPage row actions', () => {
  const blockedRoute = { ...makeRoute('r3', 'held'), status: 'Blocked' };
  const openMenu = async (link: string) => {
    fireEvent.click(await screen.findByRole('button', { name: `Actions for ${link}` }));
    return screen.findByRole('menu');
  };
  const items = (menu: HTMLElement) => within(menu).getAllByRole('menuitem').map((m) => m.textContent);

  it('offers Copy URL, QR Code, Edit and Delete for an active route without opening it', async () => {
    renderAt('/routes');
    const menu = await openMenu('first');
    expect(items(menu)).toEqual(['Copy URL', 'QR Code', 'Edit', 'Delete']);
    expect(currentPath()).toBe('/routes');
  });

  it('offers no Unblock for a blocked route and says only an administrator can lift it', async () => {
    const malware = { ...blockedRoute, block_reason: 'MALWARE' };
    mockedApi.routes.list.mockResolvedValue({ data: [listedRoute, malware] });
    renderAt('/routes');
    expect(items(await openMenu('held'))).toEqual(['Copy URL', 'QR Code', 'Edit', 'Delete']);
    const note = await screen.findByTestId('route-block-note');
    expect(note).toHaveTextContent('Blocked by a safety check: malware.');
    expect(note).toHaveTextContent('Only an administrator can lift the block');
  });

  it('marks a route blocked by an administrator, without the admin reason', async () => {
    const adminBlocked = { ...makeRoute('r4', 'abuse'), status: 'Active', admin_blocked: true };
    mockedApi.routes.list.mockResolvedValue({ data: [adminBlocked] });
    renderAt('/routes');
    expect(await screen.findByTestId('route-block-note')).toHaveTextContent(
      'Blocked by an administrator. Contact support'
    );
    expect(screen.getAllByText('Blocked').length).toBeGreaterThan(0);
    expect(screen.queryByText('Active', { selector: '.badge' })).toBeNull();
    expect(items(await openMenu('abuse'))).toEqual(['Copy URL', 'QR Code', 'Edit', 'Delete']);
  });

  it('tells the owner on the route page that an administrator blocked it', async () => {
    const adminBlocked = { ...makeRoute('r4', 'abuse'), admin_blocked: true };
    mockedApi.routes.list.mockResolvedValue({ data: [adminBlocked] });
    renderAt('/routes/r4');
    await screen.findByRole('heading', { name: 'abuse' });
    const notes = screen.getAllByTestId('route-block-note');
    const onPage = notes.find((n) => n.getAttribute('role') === 'status');
    expect(onPage).toHaveTextContent('Blocked by an administrator. Contact support to have it reviewed.');
    expect(screen.queryByRole('button', { name: /unblock/i })).toBeNull();
  });

  it('shows no block note on an active route', async () => {
    renderAt('/routes');
    await screen.findByRole('button', { name: 'Actions for first' });
    expect(screen.queryByTestId('route-block-note')).toBeNull();
  });

  it('shows the actions button without hovering', async () => {
    renderAt('/routes');
    expect(await screen.findByRole('button', { name: 'Actions for first' })).toBeVisible();
  });

  it('is usable from the keyboard', async () => {
    renderAt('/routes');
    const button = await screen.findByRole('button', { name: 'Actions for first' });
    fireEvent.keyDown(button, { key: 'ArrowDown' });
    const menu = await screen.findByRole('menu');
    await waitFor(() => expect(within(menu).getByRole('menuitem', { name: 'Copy URL' })).toHaveFocus());
    fireEvent.keyDown(menu, { key: 'ArrowDown' });
    expect(within(menu).getByRole('menuitem', { name: 'QR Code' })).toHaveFocus();
    fireEvent.keyDown(menu, { key: 'End' });
    expect(within(menu).getByRole('menuitem', { name: 'Delete' })).toHaveFocus();
    fireEvent.keyDown(menu, { key: 'Escape' });
    expect(screen.queryByRole('menu')).toBeNull();
    expect(button).toHaveFocus();
  });

  it('edits from the menu', async () => {
    renderAt('/routes');
    fireEvent.click(within(await openMenu('first')).getByRole('menuitem', { name: 'Edit' }));
    expect(currentPath()).toBe('/routes/r1/edit');
  });

  it('copies the short URL', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, { clipboard: { writeText } });
    renderAt('/routes');
    fireEvent.click(within(await openMenu('first')).getByRole('menuitem', { name: 'Copy URL' }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith('https://sho.rt/first'));
  });

  it('reloads the page after deleting', async () => {
    mockShowConfirm.mockResolvedValue(true);
    mockedApi.routes.delete.mockResolvedValue(undefined);
    renderAt('/routes');
    const menu = await openMenu('first');
    const loads = mockedApi.routes.list.mock.calls.length;
    fireEvent.click(within(menu).getByRole('menuitem', { name: 'Delete' }));
    await waitFor(() => expect(mockedApi.routes.delete).toHaveBeenCalledWith('ws1', 'r1'));
    await waitFor(() => expect(mockedApi.routes.list.mock.calls.length).toBeGreaterThan(loads));
  });

  it('does not delete when the confirmation is declined', async () => {
    mockShowConfirm.mockResolvedValue(false);
    renderAt('/routes');
    fireEvent.click(within(await openMenu('first')).getByRole('menuitem', { name: 'Delete' }));
    await waitFor(() => expect(mockShowConfirm).toHaveBeenCalled());
    expect(mockedApi.routes.delete).not.toHaveBeenCalled();
  });

});

describe('RoutesPage selection and comparison', () => {
  const second = makeRoute('r2', 'second');
  const third = makeRoute('r3', 'third');
  const rail = () => screen.getByTestId('routes-rail');
  const railLinks = () => within(rail()).getAllByRole('link').map((l) => l.textContent?.match(/^\S+?(?=Active|$)/)?.[0]);
  const box = (link: string) => screen.getByRole('checkbox', { name: `Select ${link}` });
  const compareUrl = '/routes/r1?compare=r1,r2';

  beforeEach(() => {
    mockedApi.routes.list.mockResolvedValue({ data: [listedRoute, second, third] });
  });

  it('selects a route from its checkbox without opening it', async () => {
    renderAt('/routes');
    await screen.findByText('first');
    fireEvent.click(box('first'));
    expect(box('first')).toBeChecked();
    expect(currentPath()).toBe('/routes');
    expect(screen.getByTestId('routes-selected-count')).toHaveTextContent('1 selected');
    expect(screen.queryByRole('button', { name: /Compare/ })).toBeNull();
  });

  it('toggles from the tap zone around the checkbox without opening the route', async () => {
    renderAt('/routes');
    await screen.findByText('first');
    const zone = box('first').closest('label')!;
    expect(zone).toHaveClass('rp-route-card-select');
    fireEvent.click(zone);
    expect(box('first')).toBeChecked();
    expect(currentPath()).toBe('/routes');
    fireEvent.click(zone);
    expect(box('first')).not.toBeChecked();
    expect(currentPath()).toBe('/routes');
  });

  it('still opens the route from the card outside the tap zone', async () => {
    renderAt('/routes');
    await screen.findByText('first');
    fireEvent.click(box('first').closest('li')!);
    await waitFor(() => expect(currentPath()).toBe('/routes/r1'));
  });

  it('keeps a selection across pages', async () => {
    const page = (n: number, routes: any[]) => ({
      data: routes,
      pagination: { page: n, page_size: 50, total_count: 60, total_pages: 2 },
    });
    mockedApi.routes.list.mockImplementation((_ws: string, { page: n }: any) =>
      Promise.resolve(n === 2 ? page(2, [second]) : page(1, [listedRoute]))
    );
    renderAt('/routes');
    await screen.findByText('first');
    fireEvent.click(box('first'));
    fireEvent.click(screen.getByRole('button', { name: 'Page 2' }));
    await screen.findByText('second');
    fireEvent.click(box('second'));
    expect(screen.getByTestId('routes-selected-count')).toHaveTextContent('2 selected');
    fireEvent.click(screen.getByRole('button', { name: 'Page 1' }));
    await screen.findByText('first');
    expect(box('first')).toBeChecked();
  });

  it('clears the selection', async () => {
    renderAt('/routes');
    await screen.findByText('first');
    fireEvent.click(box('first'));
    fireEvent.click(box('second'));
    fireEvent.click(screen.getByRole('button', { name: /Clear/ }));
    expect(box('first')).not.toBeChecked();
    expect(screen.queryByRole('group', { name: 'Selected routes' })).toBeNull();
  });

  it('clears the selection when the user switches workspace', async () => {
    const { rerender } = renderAt('/routes');
    await screen.findByText('first');
    fireEvent.click(box('first'));
    mockWorkspaceState = { workspaces: [], currentWorkspaceId: 'ws2' };
    rerender(
      <MemoryRouter initialEntries={['/routes']}>
        <RoutesPage />
        <LocationProbe />
      </MemoryRouter>
    );
    await waitFor(() => expect(box('first')).not.toBeChecked());
    expect(screen.queryByRole('group', { name: 'Selected routes' })).toBeNull();
  });

  it('compares the selected routes in the order they were selected', async () => {
    renderAt('/routes');
    await screen.findByText('first');
    fireEvent.click(box('second'));
    fireEvent.click(box('first'));
    fireEvent.click(box('third'));
    fireEvent.click(screen.getByRole('button', { name: /Compare/ }));
    expect(currentPath()).toBe('/routes/r2');
    expect(currentSearch()).toBe('?compare=r2,r1,r3');
    expect(await screen.findByRole('heading', { name: 'second' })).toBeInTheDocument();
    expect(railLinks()).toEqual(['second', 'first', 'third']);
    expect(within(rail()).getByRole('link', { name: /^second/ })).toHaveAttribute('aria-current', 'page');
  });

  it('shows no rail beside a single route, a form or the QR designer', async () => {
    for (const path of ['/routes/r1', '/routes/new', '/routes/r1/edit', '/routes/r1/qr']) {
      const { container, unmount } = renderAt(path);
      await waitFor(() => expect(pageRoot(container)).toHaveClass('has-detail'));
      await screen.findByRole('button', { name: 'Routes', hidden: true });
      expect(screen.queryByTestId('routes-rail')).toBeNull();
      expect(pageRoot(container)).not.toHaveClass('with-rail');
      unmount();
    }
  });

  it('opens a single route without a comparison from its card', async () => {
    renderAt('/routes');
    fireEvent.click(await screen.findByText('example.com/first'));
    expect(currentPath()).toBe('/routes/r1');
    expect(currentSearch()).toBe('');
    await screen.findByRole('heading', { name: 'first' });
    expect(screen.queryByTestId('routes-rail')).toBeNull();
  });

  it('shows each compared route with status and short URL but no destination', async () => {
    renderAt(compareUrl);
    await screen.findByRole('heading', { name: 'first' });
    const card = within(rail()).getByRole('link', { name: /^second/ });
    expect(within(card).getByText('Active')).toBeInTheDocument();
    expect(within(card).getByText('sho.rt/second')).toBeInTheDocument();
    expect(within(card).queryByText(/example\.com/)).toBeNull();
  });

  it('moves between compared routes and keeps the comparison', async () => {
    const { container } = renderAt(compareUrl);
    await screen.findByRole('heading', { name: 'first' });
    expect(pageRoot(container)).toHaveClass('with-rail');
    fireEvent.click(within(rail()).getByRole('link', { name: /^second/ }));
    expect(currentPath()).toBe('/routes/r2');
    expect(currentSearch()).toBe('?compare=r1,r2');
    expect(await screen.findByRole('heading', { name: 'second' })).toBeInTheDocument();
    expect(railLinks()).toEqual(['first', 'second']);
    expect(within(rail()).getByRole('link', { name: /^second/ })).toHaveAttribute('aria-current', 'page');
  });

  it('offers no search or Load more in the comparison rail', async () => {
    renderAt(compareUrl);
    await screen.findByRole('heading', { name: 'first' });
    expect(within(rail()).queryByRole('textbox')).toBeNull();
    expect(within(rail()).queryByRole('button', { name: 'Load more' })).toBeNull();
  });

  it('lists compared routes that are not on the loaded page, in URL order', async () => {
    const far = makeRoute('r7', 'far-away');
    const farther = makeRoute('r8', 'farther');
    mockedApi.routes.get.mockImplementation((_ws: string, id: string) =>
      id === 'r7' ? Promise.resolve(far) : id === 'r8' ? Promise.resolve(farther) : Promise.reject(new Error('nf'))
    );
    renderAt('/routes/r8?compare=r8,r1,r7');
    expect(await screen.findByRole('heading', { name: 'farther' })).toBeInTheDocument();
    await waitFor(() => expect(railLinks()).toEqual(['farther', 'first', 'far-away']));
    expect(mockedApi.routes.get).toHaveBeenCalledWith('ws1', 'r7');
    expect(mockedApi.routes.get).not.toHaveBeenCalledWith('ws1', 'r1');
  });

  it('drops compared routes that cannot be found', async () => {
    renderAt('/routes/r1?compare=r1,gone,r2');
    await screen.findByRole('heading', { name: 'first' });
    await waitFor(() => expect(mockedApi.routes.get).toHaveBeenCalledWith('ws1', 'gone'));
    await waitFor(() => expect(railLinks()).toEqual(['first', 'second']));
    expect(currentPath()).toBe('/routes/r1');
  });

  it('is not changed by the list filter', async () => {
    renderAt('/routes');
    await screen.findByText('first');
    fireEvent.click(box('first'));
    fireEvent.click(box('second'));
    // The filter hides the routes from the list; they can still be fetched.
    mockedApi.routes.list.mockResolvedValue({ data: [] });
    mockedApi.routes.get.mockImplementation((_ws: string, id: string) => Promise.resolve(id === 'r1' ? listedRoute : second));
    fireEvent.click(screen.getByRole('button', { name: /All statuses/ }));
    fireEvent.click(await screen.findByRole('button', { name: 'Blocked' }));
    await waitFor(() =>
      expect(mockedApi.routes.list).toHaveBeenLastCalledWith('ws1', expect.objectContaining({ status: 'Blocked' }))
    );
    await screen.findByText('No routes found');
    fireEvent.click(screen.getByRole('button', { name: /Compare/ }));
    expect(await screen.findByRole('heading', { name: 'first' })).toBeInTheDocument();
    expect(railLinks()).toEqual(['first', 'second']);
  });

  it('returns to the list from the rail with the selection kept', async () => {
    renderAt('/routes');
    await screen.findByText('first');
    fireEvent.click(box('first'));
    fireEvent.click(box('second'));
    fireEvent.click(screen.getByRole('button', { name: /Compare/ }));
    fireEvent.click(await screen.findByRole('button', { name: /All routes/ }));
    expect(currentPath()).toBe('/routes');
    expect(await screen.findByRole('list', { name: 'Routes' })).toBeInTheDocument();
    expect(box('first')).toBeChecked();
    expect(box('second')).toBeChecked();
  });

  it.each(['/routes/r1/edit', '/routes/r1/qr'])('is dimmed and inert on %s in a comparison', async (path) => {
    renderAt(`${path}?compare=r1,r2`);
    const link = await within(await screen.findByTestId('routes-rail')).findByRole('link', { name: /^second/ });
    expect(rail()).toHaveClass('inert');
    fireEvent.click(link);
    expect(currentPath()).toBe(path);
  });

  it('is active beside compared analytics', async () => {
    renderAt(compareUrl);
    await screen.findByRole('heading', { name: 'first' });
    expect(rail()).not.toHaveClass('inert');
  });

  it('keeps the comparison while editing a compared route', async () => {
    renderAt(compareUrl);
    fireEvent.click(await screen.findByText('Edit Route'));
    expect(currentPath()).toBe('/routes/r1/edit');
    expect(currentSearch()).toBe('?compare=r1,r2');
    await screen.findByTestId('route-form');
    expect(rail()).toHaveClass('inert');
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(currentPath()).toBe('/routes/r1');
    expect(currentSearch()).toBe('?compare=r1,r2');
  });

  it('keeps the comparison after cancelling or saving an edit', async () => {
    mockedApi.routes.update.mockResolvedValue(listedRoute);
    renderAt('/routes/r1/edit?compare=r1,r2');
    fireEvent.click(await screen.findByText('Cancel form'));
    expect(currentSearch()).toBe('?compare=r1,r2');
    fireEvent.click(await screen.findByText('Edit Route'));
    fireEvent.click(await screen.findByText('Save form'));
    await waitFor(() => expect(currentPath()).toBe('/routes/r1'));
    expect(currentSearch()).toBe('?compare=r1,r2');
  });

  // Period totals per route, answered when the test says so.
  const deferDailyStats = () => {
    const pending: Record<string, (totals: any) => void> = {};
    mockedApi.clickstream.getSummaryStats.mockImplementation(
      (_ws: string, { route_id }: any) => new Promise((resolve) => { pending[route_id] = resolve; })
    );
    return pending;
  };
  const day = (clicks: number) => summary(clicks);
  const totalClicks = () => screen.getByTestId('route-total-clicks').textContent;

  it('keeps the previous figures in place while the next compared route loads', async () => {
    const pending = deferDailyStats();
    renderAt(compareUrl);
    await waitFor(() => expect(pending.r1).toBeDefined());
    await act(async () => pending.r1(day(11)));
    await waitFor(() => expect(totalClicks()).toBe('11'));

    fireEvent.click(within(rail()).getByRole('link', { name: /^second/ }));
    expect(await screen.findByRole('heading', { name: 'second' })).toBeInTheDocument();
    // No spinner in place of the figures: the page keeps its height.
    expect(screen.queryByText('Loading analytics...')).toBeNull();
    expect(totalClicks()).toBe('11');
    expect(screen.getByTestId('route-analytics-body')).toHaveClass('content-refreshing');

    await waitFor(() => expect(pending.r2).toBeDefined());
    await act(async () => pending.r2(day(22)));
    await waitFor(() => expect(totalClicks()).toBe('22'));
  });

  it('shows only the current route\'s countries, each once, when moving between compared routes', async () => {
    const geo = (country: string, location: string, total_clicks: number) => ({
      country, continent: 'EU', location, total_clicks, unique_clicks: total_clicks, unique_ips: total_clicks,
    });
    const byRoute: Record<string, any[]> = {
      r1: [geo('de', 'Berlin', 5), geo('de', 'Munich', 3), geo('fr', 'Paris', 2)],
      r2: [geo('us', 'Austin', 4), geo('us', 'Boston', 1), geo('es', 'Madrid', 1)],
    };
    mockedApi.clickstream.getSummaryStats.mockResolvedValue(day(10));
    mockedApi.clickstream.getGeographicStats.mockImplementation((_ws: string, { route_id: routeId }: any) => Promise.resolve(byRoute[routeId]));
    const countries = () =>
      within(screen.getByRole('list', { name: 'Top countries' })).getAllByRole('listitem').map((row) => row.textContent);

    renderAt(compareUrl);
    await waitFor(() => expect(countries()).toEqual(['1Germany880%', '2France220%']));

    for (const [link, expected] of [
      ['second', ['1United States550%', '2Spain110%']],
      ['first', ['1Germany880%', '2France220%']],
      ['second', ['1United States550%', '2Spain110%']],
    ] as const) {
      fireEvent.click(within(rail()).getByRole('link', { name: new RegExp(`^${link}`) }));
      await waitFor(() => expect(countries()).toEqual(expected));
    }
  });

  it('keeps the selected figure when moving between compared routes', async () => {
    renderAt(compareUrl);
    fireEvent.click(await screen.findByRole('button', { name: /^Visitors/ }));
    expect(screen.getByRole('heading', { name: 'Visitors Over Time' })).toBeInTheDocument();
    fireEvent.click(within(rail()).getByRole('link', { name: /^second/ }));
    await waitFor(() => expect(screen.getByTestId('route-short-url')).toHaveTextContent('second'));
    expect(screen.getByRole('button', { name: /^Visitors/ })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('heading', { name: 'Visitors Over Time' })).toBeInTheDocument();
  });

  it('says when analytics could not be loaded and loads them again on Retry', async () => {
    mockedApi.clickstream.getSummaryStats.mockRejectedValueOnce(new Error('down'));
    renderAt('/routes/r1');
    expect(await screen.findByText('Analytics could not be loaded')).toBeInTheDocument();
    expect(screen.queryByText(/will be displayed here/)).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: /Retry/ }));
    await waitFor(() => expect(totalClicks()).toBe('0'));
    expect(screen.getByText('No geographic data')).toBeInTheDocument();
  });

  it('ignores a slower answer for the route the user left', async () => {
    const pending = deferDailyStats();
    renderAt(compareUrl);
    await waitFor(() => expect(pending.r1).toBeDefined());
    const firstAnswer = pending.r1;
    fireEvent.click(within(rail()).getByRole('link', { name: /^second/ }));
    await waitFor(() => expect(pending.r2).toBeDefined());
    await act(async () => pending.r2(day(22)));
    await waitFor(() => expect(totalClicks()).toBe('22'));
    await act(async () => firstAnswer(day(11)));
    expect(totalClicks()).toBe('22');
  });

  it('keeps the comparison from the QR designer back to the analytics', async () => {
    renderAt('/routes/r1/qr?compare=r1,r2');
    await screen.findByTestId('qr-designer');
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(currentPath()).toBe('/routes/r1');
    expect(currentSearch()).toBe('?compare=r1,r2');
  });
});

describe('RoutesPage route analytics header', () => {
  const longDest = `https://shop.example.com/${'category/'.repeat(35)}item?utm_source=x`;

  it('shows a long destination on one cut-off line with the full URL on hover', async () => {
    mockedApi.routes.list.mockResolvedValue({ data: [{ ...listedRoute, dest: longDest }] });
    renderAt('/routes/r1');
    const dest = await screen.findByTestId('route-destination');
    expect(dest).toHaveTextContent(longDest);
    expect(dest).toHaveAttribute('title', longDest);
    expect(dest).toHaveClass('rd-dest');
    expect(screen.getByRole('heading', { name: 'first' })).toHaveClass('rd-link');
  });

  it('copies the full destination and confirms it', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, { clipboard: { writeText } });
    mockedApi.routes.list.mockResolvedValue({ data: [{ ...listedRoute, dest: longDest }] });
    renderAt('/routes/r1');
    fireEvent.click(await screen.findByRole('button', { name: 'Copy destination' }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(longDest));
    expect(await screen.findByRole('button', { name: 'Copied' })).toBeInTheDocument();
  });

  it('shows the short URL with copy and open controls', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, { clipboard: { writeText } });
    renderAt('/routes/r1');
    const short = await screen.findByTestId('route-short-url');
    expect(short).toHaveTextContent('sho.rt/first');
    expect(short).toHaveAttribute('title', 'https://sho.rt/first');
    const open = screen.getByRole('link', { name: 'Open short URL in a new tab' });
    expect(open).toHaveAttribute('href', 'https://sho.rt/first');
    expect(open).toHaveAttribute('rel', 'noopener noreferrer');
    fireEvent.click(screen.getByRole('button', { name: 'Copy short URL' }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith('https://sho.rt/first'));
  });

  it('opens the destination in a new tab', async () => {
    renderAt('/routes/r1');
    const open = await screen.findByRole('link', { name: 'Open destination in a new tab' });
    expect(open).toHaveAttribute('href', 'https://example.com/first');
    expect(open).toHaveAttribute('target', '_blank');
    expect(open).toHaveAttribute('rel', 'noopener noreferrer');
  });
});

describe('RoutesPage moving a route', () => {
  const workspace = (id: string, name: string, extra = {}) => ({ id, name, owner_id: 'o1', user_role: 'Owner', ...extra });
  const launch = workspace('ws1', 'Launch');
  const marketing = workspace('ws2', 'Marketing');
  const inWorkspaces = (...others: any[]) => {
    mockWorkspaceState = { workspaces: [launch, ...others], currentWorkspaceId: 'ws1', refreshEntitlements: vi.fn() };
  };
  const openMenu = async () => {
    fireEvent.click(await screen.findByRole('button', { name: 'Actions for first' }));
    return screen.findByRole('menu');
  };
  const openDialog = async () => {
    fireEvent.click(within(await openMenu()).getByRole('menuitem', { name: 'Move' }));
    return screen.findByRole('dialog', { name: 'Move route' });
  };

  it('is offered between Edit and Delete', async () => {
    inWorkspaces(marketing);
    renderAt('/routes');
    const items = within(await openMenu()).getAllByRole('menuitem').map((m) => m.textContent);
    expect(items).toEqual(['Copy URL', 'QR Code', 'Edit', 'Move', 'Delete']);
    expect(currentPath()).toBe('/routes');
  });

  it.each([
    ['no other workspace', []],
    ['another Owner', [workspace('ws3', 'Theirs', { owner_id: 'o2', user_role: 'Admin' })]],
    ['only the role Member', [workspace('ws3', 'Reading', { user_role: 'Member' })]],
    ['a suspended workspace', [workspace('ws3', 'Paused', { suspended_by_plan: true })]],
  ])('is not offered with %s', async (_case, others) => {
    inWorkspaces(...others);
    renderAt('/routes');
    expect(within(await openMenu()).queryByRole('menuitem', { name: 'Move' })).toBeNull();
  });

  it('says where the route went and keeps the workspace selected', async () => {
    inWorkspaces(marketing);
    mockedApi.routes.move.mockResolvedValue({ ...listedRoute });
    renderAt('/routes');
    const dialog = await openDialog();
    mockedApi.routes.list.mockResolvedValue({ data: [] });
    // The only workspace it can go to is chosen already.
    fireEvent.click(within(dialog).getByRole('button', { name: 'Move' }));
    await waitFor(() => expect(mockedApi.routes.move).toHaveBeenCalledWith('ws1', 'r1', 'ws2'));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(mockShowToast).toHaveBeenCalledWith('first is now in “Marketing”', 'success');
    await waitFor(() => expect(screen.queryByText('first')).toBeNull());
    expect(mockedApi.routes.list.mock.calls.every(([ws]) => ws === 'ws1')).toBe(true);
    expect(currentPath()).toBe('/routes');
  });

  it('asks which workspace when there are several', async () => {
    inWorkspaces(marketing, workspace('ws3', 'Events'), workspace('ws4', 'Theirs', { owner_id: 'o2' }));
    mockedApi.routes.move.mockResolvedValue({ ...listedRoute });
    renderAt('/routes');
    const dialog = await openDialog();
    expect(within(dialog).getByRole('button', { name: 'Move' })).toBeDisabled();
    fireEvent.click(within(dialog).getByRole('button', { name: /^Move to/ }));
    expect(screen.queryByRole('button', { name: 'Theirs' })).toBeNull();
    fireEvent.click(await screen.findByRole('button', { name: 'Events' }));
    fireEvent.click(within(dialog).getByRole('button', { name: 'Move' }));
    await waitFor(() => expect(mockedApi.routes.move).toHaveBeenCalledWith('ws1', 'r1', 'ws3'));
  });

  it('stays open with the reason when it is refused', async () => {
    inWorkspaces(marketing);
    mockedApi.routes.move.mockRejectedValue({ response: { data: { message: 'To move a route, both workspaces need the same Owner' } } });
    renderAt('/routes');
    const dialog = await openDialog();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Move' }));
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('both workspaces need the same Owner');
    expect(within(dialog).getByRole('button', { name: 'Move' })).toBeEnabled();
    expect(mockShowToast).not.toHaveBeenCalled();
    expect(screen.getByText('first', { selector: 'a, a *' })).toBeInTheDocument();
  });

  it('creates a route in another workspace and says so', async () => {
    inWorkspaces(marketing);
    mockFormWorkspace = 'ws2';
    mockedApi.routes.create.mockResolvedValue(makeRoute('r5', 'fifth'));
    renderAt('/routes/new');
    fireEvent.click(await screen.findByText('Save form'));
    await waitFor(() => expect(currentPath()).toBe('/routes'));
    expect(mockedApi.routes.create).toHaveBeenCalledWith('ws2', { link: 'saved' });
    expect(mockShowToast).toHaveBeenCalledWith('fifth was created in “Marketing”', 'success');
  });
});

describe('RoutesPage for a route of another workspace', () => {
  const workspaces = [{ id: 'ws1', name: 'Launch' }, { id: 'ws2', name: 'Marketing' }];
  const absent = { response: { status: 404 } };

  it('says that it is not in this one, and leads back to the list', async () => {
    mockWorkspaceState = { workspaces, currentWorkspaceId: 'ws1' };
    mockedApi.routes.get.mockRejectedValue(absent);
    renderAt('/routes/r9');
    expect(await screen.findByRole('heading', { name: 'This route isn\'t in “Launch”' })).toBeInTheDocument();
    expect(screen.getByText(/switch to that one at the top/)).toBeInTheDocument();
    expect(currentPath()).toBe('/routes/r9');
    fireEvent.click(screen.getByRole('button', { name: 'Back to routes' }));
    expect(currentPath()).toBe('/routes');
  });

  it('shows it once its workspace is selected', async () => {
    mockWorkspaceState = { workspaces, currentWorkspaceId: 'ws1' };
    mockedApi.routes.get.mockImplementation((ws: string) =>
      ws === 'ws2' ? Promise.resolve({ ...unlistedRoute, properties: { ...unlistedRoute.properties, workspace_id: 'ws2' } }) : Promise.reject(absent)
    );
    const { rerender } = renderAt('/routes/r9');
    await screen.findByRole('heading', { name: /isn't in “Launch”/ });
    mockWorkspaceState = { workspaces, currentWorkspaceId: 'ws2' };
    await act(async () => {
      rerender(
        <MemoryRouter initialEntries={['/routes/r9']}>
          <RoutesPage />
          <LocationProbe />
        </MemoryRouter>
      );
    });
    expect(await screen.findByRole('heading', { name: 'deep-linked' })).toBeInTheDocument();
    expect(currentPath()).toBe('/routes/r9');
    expect(mockedApi.clickstream.getSummaryStats.mock.calls.every(([ws]) => ws === 'ws2')).toBe(true);
  });
});

describe('RoutesPage in a workspace suspended by plan', () => {
  const suspended = (value: boolean) => ({
    workspaces: [],
    currentWorkspaceId: 'ws1',
    entitlements: {
      workspace_id: 'ws1',
      entitlements: { plan_key: 'free', values: {} },
      suspended: value,
      member_usage: { used: 0, suspended: 0 },
    },
  });

  it('hides creating, editing and deleting routes and says why', async () => {
    mockWorkspaceState = suspended(true);
    renderAt('/routes');
    fireEvent.click(await screen.findByRole('button', { name: 'Actions for first' }));
    const menu = await screen.findByRole('menu');
    expect(within(menu).getAllByRole('menuitem').map((m) => m.textContent)).toEqual(['Copy URL', 'QR Code']);
    expect(screen.queryByRole('button', { name: /new route/i })).toBeNull();
    expect(screen.getByRole('note')).toHaveTextContent(/read-only/);
  });

  it('hides editing on the route analytics of a read-only workspace', async () => {
    mockWorkspaceState = suspended(true);
    renderAt('/routes/r1');
    expect(await screen.findByRole('heading', { name: 'first' })).toBeInTheDocument();
    expect(screen.queryByText('Edit Route')).toBeNull();
    expect(screen.getByRole('note')).toHaveTextContent(/read-only/);
  });

  it('keeps them when the workspace is active', async () => {
    mockWorkspaceState = suspended(false);
    renderAt('/routes/r1');
    expect(await screen.findByRole('heading', { name: 'first' })).toBeInTheDocument();
    expect(screen.getByText('Edit Route')).toBeInTheDocument();
    expect(screen.queryByRole('note')).toBeNull();
  });
});

describe('RoutesPage and the route limit', () => {
  const owner = (routes: { used: number; suspended: number }, role = 'Owner') => ({
    workspaces: [{ id: 'ws1', name: 'w', user_role: role }],
    currentWorkspaceId: 'ws1',
    refreshEntitlements: vi.fn().mockResolvedValue(undefined),
    entitlements: {
      workspace_id: 'ws1',
      entitlements: { plan_key: 'free', values: { routes: 2 } },
      suspended: false,
      member_usage: { used: 0, suspended: 0 },
      route_usage: routes,
      click_usage: { used: 0, resets_at: '2027-01-01T00:00:00Z' },
    },
  });

  it('locks New route at the Owner\'s limit and says why', async () => {
    mockWorkspaceState = owner({ used: 2, suspended: 0 });
    renderAt('/routes');
    const create = await screen.findByRole('button', { name: /New route/ });
    expect(create).toBeDisabled();
    expect(screen.getByTestId('plan-lock-routes')).toBeInTheDocument();
    expect(screen.getByRole('note')).toHaveTextContent("The Owner's plan allows 2 routes, and 2 are in use.");
  });

  it('keeps New route open below the limit', async () => {
    mockWorkspaceState = owner({ used: 1, suspended: 0 });
    renderAt('/routes');
    expect(await screen.findByRole('button', { name: /New route/ })).toBeEnabled();
    expect(screen.queryByTestId('plan-lock-routes')).toBeNull();
  });

  it('marks suspended routes and lets the Owner swap one in', async () => {
    const suspended = { ...makeRoute('r2', 'second'), suspended_by_plan: true };
    mockedApi.routes.list.mockResolvedValue({ data: [listedRoute, suspended] });
    mockedApi.plans.swapRoute.mockResolvedValue(undefined);
    mockWorkspaceState = owner({ used: 3, suspended: 1 });
    renderAt('/routes');
    expect(await screen.findByText('Suspended by plan')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Actions for second' }));
    const swap = await screen.findByRole('group', { name: 'Make second active in place of' });
    fireEvent.click(within(swap).getByRole('menuitem', { name: 'first' }));
    const loads = mockedApi.routes.list.mock.calls.length;
    await waitFor(() => expect(mockedApi.plans.swapRoute).toHaveBeenCalledWith('ws1', 'r2', 'r1'));
    await waitFor(() => expect(mockWorkspaceState.refreshEntitlements).toHaveBeenCalled());
    expect(mockedApi.routes.list.mock.calls.length).toBeGreaterThan(loads);
  });

  it('shows no swap to members who are not the Owner', async () => {
    mockedApi.routes.list.mockResolvedValue({ data: [listedRoute, { ...makeRoute('r2', 'second'), suspended_by_plan: true }] });
    mockWorkspaceState = owner({ used: 3, suspended: 1 }, 'Admin');
    renderAt('/routes');
    expect(await screen.findByText('Suspended by plan')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Actions for second' }));
    await screen.findByRole('menu');
    expect(screen.queryByRole('group', { name: 'Make second active in place of' })).toBeNull();
  });
});

describe('RoutesPage route analytics over the click limit', () => {
  const overLimit = (used: number) => ({
    workspaces: [{ id: 'ws1', name: 'w', user_role: 'Member' }],
    currentWorkspaceId: 'ws1',
    entitlements: {
      workspace_id: 'ws1',
      entitlements: { plan_key: 'free', values: { monthly_clicks: 10_000 } },
      suspended: false,
      member_usage: { used: 0, suspended: 0 },
      click_usage: { used, resets_at: '2027-01-01T00:00:00Z' },
    },
  });

  it('shows the paused panel instead of charts when the Owner is over the limit', async () => {
    mockWorkspaceState = overLimit(12_000);
    renderAt('/routes/r1');
    expect(await screen.findByTestId('analytics-paused')).toHaveTextContent(
      /12,000 clicks this month, more than the 10,000.*Links keep working.*January 1/
    );
    expect(screen.queryByText('Total Clicks')).toBeNull();
  });

  it('shows it as soon as the API refuses analytics for the click limit', async () => {
    mockWorkspaceState = overLimit(9_000); // entitlements not yet refreshed
    renderAt('/routes/r1');
    expect(await screen.findByRole('heading', { name: 'first' })).toBeInTheDocument();
    expect(screen.queryByTestId('analytics-paused')).toBeNull();
    act(() => {
      window.dispatchEvent(new CustomEvent('shortas:upgrade-required', {
        detail: { key: 'monthly_clicks', value: 10_000, usage: 10_200 },
      }));
    });
    expect(await screen.findByTestId('analytics-paused')).toHaveTextContent(/10,200 clicks/);
  });
});

describe('RoutesPage route analytics layout', () => {
  const conversion = (id: string, name: string, conversions: number) => ({
    conversion: { id, name, status: 'Active', currency: 'EUR' },
    summary: {
      current: { conversions, clicks: 40, converting_clicks: conversions, rate: 0.1, currencies: [], unattributed: 0 },
      previous: { conversions: 0, clicks: 0, converting_clicks: 0, rate: null, currencies: [], unattributed: 0 },
      incomplete_from: '2026-12-01',
    },
  });

  const openRoute = async () => {
    const view = renderAt('/routes/r1');
    await screen.findByTestId('route-total-clicks');
    await waitFor(() => expect(mockedApi.clickstream.getTopDestinations).toHaveBeenCalled());
    return view;
  };

  it('puts Traffic Sources and Top Countries right after Clicks Over Time on a route without variants', async () => {
    mockedApi.clickstream.getDeviceStats.mockResolvedValue([
      { device_family: 'iPhone', os_family: 'iOS', total_clicks: 3, unique_clicks: 3 },
    ]);
    await openRoute();
    await screen.findByRole('list', { name: 'Devices' });
    const headings = screen.getAllByRole('heading', { level: 3 }).map((h) => h.textContent?.trim());
    const at = headings.indexOf('Clicks Over Time');
    expect(headings.slice(at, at + 3)).toEqual(['Clicks Over Time', 'Traffic Sources', 'Top Countries']);
    const later = ['Devices', 'Browsers', 'Activity', 'Geographic Distribution'];
    expect(headings.filter((h) => later.includes(h ?? ''))).toEqual(later);
    expect(screen.queryByRole('heading', { name: 'Traffic Type' })).toBeNull();
    // Each device model keeps its row, with its type's icon.
    const row = within(screen.getByRole('list', { name: 'Devices' })).getByRole('listitem');
    expect(row).toHaveTextContent('iPhone (iOS)');
    expect(row.querySelector('svg')?.getAttribute('data-icon')).toBe('mobile');
  });

  it('leaves no row behind for one destination and no conversions', async () => {
    const { container } = await openRoute();
    await new Promise((r) => setTimeout(r, 0));
    expect(screen.queryByRole('heading', { name: 'Top Destinations' })).toBeNull();
    expect(screen.queryByRole('region', { name: 'Conversions' })).toBeNull();
    // Both cards render nothing, so the row is empty and takes no space.
    const rows = Array.from(container.querySelectorAll('.ledger-pair'));
    expect(rows.filter((r) => r.children.length === 0)).toHaveLength(1);
  });

  it('shows no conversion figure for a route no conversion covers', async () => {
    await openRoute();
    await new Promise((r) => setTimeout(r, 0));
    expect(screen.queryByTestId('route-conversions-total')).toBeNull();
  });

  it('shows 0 conversions with a setup link for a covered route without any', async () => {
    mockRouteConversions = [conversion('c1', 'Purchase', 0)];
    await openRoute();
    expect(await screen.findByTestId('route-conversions-total')).toHaveTextContent('0');
    expect(screen.getByRole('link', { name: /Check setup/ })).toHaveAttribute('href', '/conversions/c1/install');
    expect(screen.queryByRole('region', { name: 'Conversions' })).toBeNull();
  });

  it('shows the total and the Conversions card for a route with conversions', async () => {
    mockRouteConversions = [conversion('c1', 'Purchase', 12)];
    await openRoute();
    expect(await screen.findByTestId('route-conversions-total')).toHaveTextContent('12');
    const card = screen.getByRole('region', { name: 'Conversions' });
    expect(within(card).getByRole('link', { name: 'Purchase' })).toHaveAttribute('href', '/conversions/c1/analytics');
  });
});
