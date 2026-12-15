import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import Dashboard from './DashboardUnified';

const mockDevice = (device_family: string, os_family: string, total_clicks: number) => ({
  device_family,
  os_family,
  total_clicks,
  unique_clicks: total_clicks,
});

jest.mock('../services/api', () => ({
  apiService: {
    domains: { getAttention: (() => Promise.resolve({ domains: [] })) },
    conversions: { workspaceSummary: (() => Promise.resolve(null)) },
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
      getTrafficTypeStats: (() => Promise.resolve([])),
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

jest.mock('./WorldMap', () => ({ __esModule: true, default: () => null }));

// The charts need a measured container; only the legends matter here.
jest.mock('recharts', () => {
  const actual = jest.requireActual('recharts');
  return { ...actual, ResponsiveContainer: () => null };
});

jest.mock('../contexts/WorkspaceContext', () => ({
  useWorkspace: () => ({ workspaces: [], currentWorkspaceId: null, entitlements: null, plan: null }),
}));

const legendOf = (title: string) => {
  const card = screen.getByRole('heading', { name: title }).closest('.chart-card') as HTMLElement;
  return card.querySelector('.db-pie-legend') as HTMLElement;
};

const legendEntries = (legend: HTMLElement) =>
  Array.from(legend.querySelectorAll('.db-pie-legend-item')).map((item) => ({
    label: item.querySelector('.db-pie-legend-label')?.textContent,
    icon: item.querySelector('svg')?.getAttribute('data-icon') ?? null,
  }));

describe('Dashboard Devices chart', () => {
  it('groups clicks by device type, with an icon per type', async () => {
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    await screen.findByRole('heading', { name: 'Devices' });
    await within(screen.getByRole('heading', { name: 'Devices' }).closest('.chart-card') as HTMLElement).findByText('Mobile');

    expect(legendEntries(legendOf('Devices'))).toEqual([
      { label: 'Mobile', icon: 'mobile' },
      { label: 'Desktop', icon: 'desktop' },
      { label: 'Tablet', icon: 'tablet' },
      { label: 'Bot', icon: 'bot' },
      { label: 'Unknown', icon: 'unknown-device' },
    ]);
  });

  it('leaves the Browsers legend without icons', async () => {
    render(<MemoryRouter><Dashboard /></MemoryRouter>);
    await screen.findByRole('heading', { name: 'Browsers' });
    await within(screen.getByRole('heading', { name: 'Browsers' }).closest('.chart-card') as HTMLElement).findByText('Chrome');

    expect(legendEntries(legendOf('Browsers'))).toEqual([
      { label: 'Chrome', icon: null },
      { label: 'Safari', icon: null },
    ]);
  });
});

describe('Dashboard key figures', () => {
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
