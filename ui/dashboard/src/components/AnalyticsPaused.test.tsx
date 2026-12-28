import { render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import Dashboard from './DashboardUnified';
import Clickstream from './ClickstreamUnified';

// Never settles: only what renders before data arrives matters here.
const pending = vi.hoisted(() => () => vi.fn(() => new Promise(() => {})));

vi.mock('../services/api', () => ({
  apiService: {
    workspaces: { getCounters: pending() },
    domains: { getAttention: pending() },
    conversions: { workspaceSummary: pending() },
    clickstream: {
      getAll: pending(),
      getStats: pending(),
      getDailyStats: pending(),
      getGeographicStats: pending(),
      getDeviceStats: pending(),
      getBrowserStats: pending(),
      getTrafficTypeStats: pending(),
      getRoutePerformance: pending(),
    },
  },
}));

vi.mock('./WorldMap', () => ({ __esModule: true, default: () => null }));

let mockState: any = {};
vi.mock('../contexts/WorkspaceContext', () => ({ useWorkspace: () => mockState }));

const workspace = (used: number) => ({
  workspaces: [{ id: 'ws1', name: 'w', user_role: 'Owner' }],
  currentWorkspaceId: 'ws1',
  entitlements: {
    workspace_id: 'ws1',
    entitlements: { plan_key: 'free', values: { monthly_clicks: 10_000, conversions: true } },
    suspended: false,
    member_usage: { used: 0, suspended: 0 },
    click_usage: { used, resets_at: '2027-01-01T00:00:00Z' },
  },
  plan: null,
});

describe.each([
  ['Dashboard', Dashboard],
  ['Clickstream', Clickstream],
])('%s over the click limit', (title, Page) => {
  it('shows the paused panel under the page title', () => {
    mockState = workspace(12_000);
    render(<MemoryRouter><Page /></MemoryRouter>);
    expect(screen.getByRole('heading', { name: title })).toBeInTheDocument();
    expect(screen.getByTestId('analytics-paused')).toHaveTextContent(/12,000 clicks this month/);
    expect(screen.getByRole('link', { name: 'Upgrade your plan' })).toHaveAttribute('href', '/settings#plan');
  });

  it('does not show it within the limit', () => {
    mockState = workspace(10_000);
    render(<MemoryRouter><Page /></MemoryRouter>);
    expect(screen.queryByTestId('analytics-paused')).toBeNull();
  });
});
