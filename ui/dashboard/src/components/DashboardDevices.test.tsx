import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import Dashboard from './DashboardUnified';
import { apiService } from '../services/api';

const mockDevice = (device_family: string, os_family: string, total_clicks: number) => ({
  device_family,
  os_family,
  total_clicks,
  unique_clicks: total_clicks,
});

// Read by the mocks below, so each test can set what needs attention.
let mockWorkspaceId: string | null = null;
let mockBlocked: { id: string; link: string }[] = [];
let mockConversions: any = null;
let mockPaused: any = null;
let mockDomains: { id: string; name: string; verification_status: string }[] = [];

vi.mock('../services/api', () => ({
  apiService: {
    domains: { getAttention: () => Promise.resolve({ domains: mockDomains, unverified_count: mockDomains.length }) },
    workspaces: {
      getCounters: () =>
        Promise.resolve({
          workspace_id: 'w1', route_count: 1, active_route_count: 1, member_count: 1,
          blocked_route_count: mockBlocked.length, blocked_routes: mockBlocked,
        }),
    },
    conversions: {
      workspaceSummary: () =>
        Promise.resolve(mockConversions ?? { current: { conversions: 0, revenue: {} }, previous: { conversions: 0, revenue: {} }, items: [] }),
    },
    clickstream: {
      getDailyStats: (() => Promise.resolve([
        { date: '2026-12-10', total_clicks: 21, unique_clicks: 21, bot_clicks: 2, human_clicks: 19 },
      ])),
      getGeographicStats: (() => Promise.resolve([
        { country: 'de', continent: 'EU', location: 'Berlin', total_clicks: 21, unique_clicks: 21, unique_ips: 21 },
      ])),
      getDeviceStats: (() => Promise.resolve([
        mockDevice('Mac', 'Mac OS X', 6),
        mockDevice('iPhone', 'iOS', 5),
        mockDevice('Pixel 8', 'Android', 4),
        mockDevice('iPad', 'iOS', 3),
        mockDevice('Spider', 'Linux', 2),
        mockDevice('Other', 'Other', 1),
      ])),
      getBrowserStats: (() => Promise.resolve([
        { user_agent_family: 'Chrome', user_agent_version: '118', total_clicks: 12, unique_clicks: 12 },
        { user_agent_family: 'Safari', user_agent_version: '17', total_clicks: 9, unique_clicks: 9 },
      ])),
      getRoutePerformance: (() => Promise.resolve([])),
      getSummaryStats: (() => Promise.resolve(
        // One visitor, once a day for a week.
        { total_clicks: 7, unique_clicks: 7, bot_clicks: 0, human_clicks: 7, visitors: 1 }
      )),
      getActivityStats: (() => Promise.resolve([])),
      getSourcesStats: (() => Promise.resolve({ sources: [], recorded_clicks: 0, not_recorded: 0, recorded_since: null })),
      getTopDestinations: (() => Promise.resolve([])),
    },
  },
}));

vi.mock('../hooks/useAnalyticsPaused', () => ({ useAnalyticsPaused: () => mockPaused }));

vi.mock('./WorldMap', () => ({ __esModule: true, default: () => null }));

// The charts need a measured container.
vi.mock('recharts', async () => {
  const actual = await vi.importActual<typeof import('recharts')>('recharts');
  return { ...actual, ResponsiveContainer: () => null };
});

vi.mock('../contexts/WorkspaceContext', () => ({
  useWorkspace: () => ({
    workspaces: mockWorkspaceId ? [{ id: mockWorkspaceId, user_role: 'Owner' }] : [],
    currentWorkspaceId: mockWorkspaceId,
    entitlements: null,
    plan: null,
  }),
}));

beforeEach(() => {
  mockWorkspaceId = 'w1';
  mockBlocked = [];
  mockDomains = [];
  mockConversions = null;
  mockPaused = null;
});

const barRows = async (name: string) => {
  const list = await screen.findByRole('list', { name });
  return within(list)
    .getAllByRole('listitem')
    .map((row) => [row.querySelector('.ci-bar-name')?.textContent, row.querySelector('svg')?.getAttribute('data-icon')]);
};

it('asks for no figures until the workspace is known', async () => {
  mockWorkspaceId = null;
  const daily = vi.spyOn(apiService.clickstream, 'getDailyStats');
  const counters = vi.spyOn(apiService.workspaces, 'getCounters');
  const page = <MemoryRouter><Dashboard /></MemoryRouter>;
  const { rerender } = render(page);
  expect(await screen.findByText('Loading dashboard...')).toBeInTheDocument();
  expect(daily).not.toHaveBeenCalled();
  expect(counters).not.toHaveBeenCalled();

  mockWorkspaceId = 'w1';
  rerender(<MemoryRouter><Dashboard /></MemoryRouter>);
  await waitFor(() => expect(daily).toHaveBeenCalledWith('w1', expect.anything()));
  expect(counters).toHaveBeenCalledWith('w1');
});

describe('Dashboard Devices and Browsers', () => {
  it('lists clicks per device type, largest first, with an icon per type', async () => {
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    expect(await barRows('Devices')).toEqual([
      ['Mobile', 'mobile'],
      ['Desktop', 'desktop'],
      ['Tablet', 'tablet'],
      ['Bot', 'bot'],
      ['Unknown', 'unknown-device'],
    ]);
  });

  it('lists browsers with their marks, and no Traffic Type chart', async () => {
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    expect(await barRows('Browsers')).toEqual([
      ['Chrome', 'chrome'],
      ['Safari', 'safari'],
    ]);
    expect(screen.queryByRole('heading', { name: 'Traffic Type' })).toBeNull();
  });
});

describe('Dashboard layout', () => {
  it('puts the most useful sections first', async () => {
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    await screen.findByRole('list', { name: 'Devices' });
    const order = [
      'Clicks Over Time',
      'Top Performing Routes',
      'Traffic Sources',
      'Top Countries',
      'Top Destinations',
      'Devices',
      'Browsers',
      'Activity',
      'Geographic Distribution',
    ];
    const headings = screen
      .getAllByRole('heading', { level: 3 })
      .map((h) => h.textContent?.trim())
      .filter((t): t is string => order.includes(t ?? ''));
    expect(headings).toEqual(order);
  });

  it('shows no Needs Attention strip when all is clear', async () => {
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    await screen.findByRole('list', { name: 'Devices' });
    expect(screen.queryByRole('region', { name: 'Needs attention' })).toBeNull();
    expect(screen.queryByText('All clear')).toBeNull();
  });

  it('names a blocked route in the strip, linking to its analytics', async () => {
    mockWorkspaceId = 'w1';
    mockBlocked = [{ id: 'r 1', link: 'go.example/sale' }];
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    const strip = await screen.findByRole('region', { name: 'Needs attention' });
    expect(within(strip).getByRole('link', { name: /go\.example\/sale/ })).toHaveAttribute('href', '/routes/r%201');
  });

  it('puts what needs attention beside the chart, after the other figures', async () => {
    mockWorkspaceId = 'w1';
    mockDomains = [{ id: 'd1', name: 'links.example', verification_status: 'Pending' }];
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    const strip = await screen.findByRole('region', { name: 'Needs attention' });
    expect(within(strip).getByRole('link', { name: /Pending.*links\.example/ })).toHaveAttribute('href', '/domains');
    const side = document.querySelector('.figures-side') as HTMLElement;
    expect(side).toContainElement(strip);
    expect(side.lastElementChild).toBe(strip);
  });

  it('offers the first conversion in one line, without a Conversions card', async () => {
    mockWorkspaceId = 'w1';
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    expect(await screen.findByRole('link', { name: 'Create a conversion' })).toHaveAttribute('href', '/conversions/new');
    expect(screen.queryByRole('region', { name: 'Conversions' })).toBeNull();
  });
});

describe('Dashboard key figures', () => {
  const labels = (selector: string) =>
    Array.from(document.querySelectorAll(`${selector} > .figure .figure-label`)).map((l) => l.textContent);

  it('has one row of tabs, with Clicks first and selected', async () => {
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    expect(await screen.findByRole('button', { name: /^Clicks/ })).toHaveAttribute('aria-pressed', 'true');
    expect(labels('.figures-row').map((l) => l?.replace(/ \(.*/, ''))).toEqual(['Clicks', 'Sessions', 'Visitors', 'Human', 'Bot']);
    expect(document.querySelector('.figures-lead')).toBeNull();
  });

  it('leaves no gap beside the chart in a workspace without conversions', async () => {
    mockWorkspaceId = 'w1';
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    await screen.findByRole('link', { name: 'Create a conversion' });
    expect(labels('.figures-side')).toEqual(['Sessions per click', 'Active Routes']);
  });

  it('puts revenue per currency and conversions beside the chart, which cannot be selected', async () => {
    mockWorkspaceId = 'w1';
    mockConversions = {
      current: { conversions: 3, revenue: { EUR: '30', USD: '12.5' } },
      previous: { conversions: 2, revenue: {} },
      items: [{ conversion: { id: 'c1', name: 'Purchase' }, summary: { current: { conversions: 3, rate: 0.1 } } }],
    };
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    expect(await screen.findByTestId('dashboard-revenue-USD')).toHaveTextContent('$12.50');
    expect(labels('.figures-side')).toEqual(['Net revenue (EUR)', 'Net revenue (USD)', 'Conversions', 'Sessions per click', 'Active Routes']);
    expect(screen.queryByRole('button', { name: /revenue|Conversions/ })).toBeNull();
  });

  it('keeps the selected figure when the period changes', async () => {
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    fireEvent.click(await screen.findByRole('button', { name: /^Bot/ }));
    fireEvent.click(screen.getByRole('button', { name: '30D' }));
    await waitFor(() => expect(screen.getByRole('button', { name: '30D' })).toHaveAttribute('aria-pressed', 'true'));
    expect(await screen.findByRole('heading', { name: 'Bot Clicks Over Time' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /^Bot/ })).toHaveAttribute('aria-pressed', 'true');
  });

  it('says why analytics are paused instead of showing figures', async () => {
    mockPaused = { used: 1200, limit: 1000, resets_at: null };
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    expect(screen.getByTestId('analytics-paused')).toHaveTextContent('1,200');
    expect(screen.queryByRole('region', { name: 'Key figures' })).toBeNull();
  });

  it('shows clicks, sessions and visitors, and nothing labelled unique', async () => {
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    expect(await screen.findByTestId('dashboard-visitors')).toHaveTextContent('1');
    expect(screen.getByTestId('dashboard-sessions')).toHaveTextContent('7');
    for (const label of ['Clicks', 'Sessions', 'Visitors', 'Sessions per click']) {
      expect(screen.getAllByText(label, { exact: true }).length).toBeGreaterThan(0);
    }
    expect(screen.queryByText(/unique/i)).toBeNull();
  });

  it('shows the activity heatmap except for 24H', async () => {
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    expect(await screen.findByRole('region', { name: 'Activity' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '24H' }));
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Activity' })).toBeNull());
    expect(screen.getByRole('region', { name: 'Traffic sources' })).toBeInTheDocument();
  });
});
