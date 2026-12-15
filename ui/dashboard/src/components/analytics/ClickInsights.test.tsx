import { render, screen, within } from '@testing-library/react';
import { apiService, RouteDto } from '../../services/api';
import {
  ActivityHeatmap,
  RouteVariants,
  TopDestinations,
  TrafficSources,
  activityGrid,
  sourceRows,
  variantLabel,
} from './ClickInsights';

jest.mock('../../services/api', () => ({
  apiService: {
    clickstream: {
      getActivityStats: jest.fn(),
      getSourcesStats: jest.fn(),
      getTopDestinations: jest.fn(),
      getVariantsStats: jest.fn(),
    },
    conversions: {
      routeSummary: jest.fn(),
      stats: jest.fn(),
    },
  },
}));

const api = apiService as unknown as {
  clickstream: Record<string, jest.Mock>;
  conversions: Record<string, jest.Mock>;
};

const source = (name: string, clicks: number) => ({
  source: name, total_clicks: clicks, unique_clicks: clicks, unique_ips: clicks,
});

const split: RouteDto = {
  id: 'r1',
  switch: '',
  link: 'go',
  dest: 'https://a.example',
  destFormat: '',
  code: 302,
  ttl: 0,
  status: 'Active',
  terminal: '',
  policy: { type: 'Conditional', conditions: [{ key: 'cond-0', condition: { rnd: { gt: 50 } }, dest: 'https://b.example' }] },
};

beforeEach(() => jest.clearAllMocks());

describe('sourceRows', () => {
  it('lists the ten largest, then Other, Direct and Not recorded', () => {
    const named = Array.from({ length: 12 }, (_, i) => source(`site${i}.example`, 100 - i));
    const recorded = named.reduce((sum, s) => sum + s.total_clicks, 0) + 30;
    const rows = sourceRows({
      sources: [source('_direct', 30), ...named],
      recorded_clicks: recorded,
      not_recorded: 40,
      recorded_since: '2026-12-01',
    });
    expect(rows.map((r) => r.label)).toEqual([
      ...named.slice(0, 10).map((s) => s.source),
      'Other',
      'Direct / unknown',
      'Not recorded',
    ]);
    // The two smallest sites: 90 + 89.
    expect(rows.slice(10).map((r) => r.clicks)).toEqual([179, 30, 40]);
  });

  it('names in-app browsers and leaves out empty groups', () => {
    const rows = sourceRows({
      sources: [source('app:instagram', 5), source('app:newapp', 2)],
      recorded_clicks: 7,
      not_recorded: 0,
      recorded_since: null,
    });
    expect(rows.map((r) => [r.label, r.note])).toEqual([
      ['Instagram', 'in-app browser'],
      ['newapp', 'in-app browser'],
    ]);
  });
});

describe('variantLabel', () => {
  it('names a variant after the destination its branch serves', () => {
    expect(variantLabel('cond-0', split)).toEqual({ label: 'https://b.example', removed: false });
    expect(variantLabel('_default', split).label).toBe('Default · https://a.example');
    expect(variantLabel('cond-7', split)).toEqual({ label: 'Removed branch (cond-7)', removed: true });
  });
});

describe('activityGrid', () => {
  it('puts each count in its weekday row and hour column', () => {
    const { grid, max } = activityGrid([
      { weekday: 1, hour: 9, total_clicks: 4, unique_clicks: 4 },
      { weekday: 7, hour: 23, total_clicks: 1, unique_clicks: 1 },
    ]);
    expect([grid[0][9], grid[6][23], max]).toEqual([4, 1, 4]);
  });
});

describe('widgets', () => {
  it('asks for activity in the browser time zone', async () => {
    api.clickstream.getActivityStats.mockResolvedValue([{ weekday: 1, hour: 9, total_clicks: 3, unique_clicks: 3 }]);
    render(<ActivityHeatmap scope={{ routeId: 'r1' }} range="7d" />);
    const cell = await screen.findByTitle(/^Mon 09:00/);
    expect(cell).toHaveAttribute('data-clicks', '3');
    const tz = Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
    expect(api.clickstream.getActivityStats).toHaveBeenCalledWith(expect.objectContaining({ routeId: 'r1', tz }));
  });

  it('says from when sources are recorded', async () => {
    api.clickstream.getSourcesStats.mockResolvedValue({
      sources: [source('news.example.com', 70), source('_direct', 30)],
      recorded_clicks: 100,
      not_recorded: 40,
      recorded_since: '2026-12-03',
    });
    render(<TrafficSources scope={{ workspaceId: 'ws1' }} range="30d" />);
    const list = await screen.findByRole('list', { name: 'Traffic sources' });
    expect(within(list).getAllByRole('listitem').map((r) => r.textContent)).toEqual([
      'news.example.com7050%',
      'Direct / unknown3021%',
      'Not recorded4029%',
    ]);
    expect(screen.getByText(/recorded since Dec 3/)).toBeInTheDocument();
  });

  it('hides top destinations of a route that sent clicks to one place', async () => {
    api.clickstream.getTopDestinations.mockResolvedValue([{ dest: 'https://a.example', total_clicks: 9, unique_visitors: 9 }]);
    const { container } = render(<TopDestinations scope={{ routeId: 'r1' }} range="7d" onlyIfSeveral />);
    await new Promise((r) => setTimeout(r, 0));
    expect(container).toBeEmptyDOMElement();
  });

  it('shows each variant with its share, conversions and rate', async () => {
    api.clickstream.getVariantsStats.mockResolvedValue({
      variants: [
        { variant: '_default', total_clicks: 500, unique_clicks: 500, unique_ips: 500 },
        { variant: 'cond-0', total_clicks: 500, unique_clicks: 500, unique_ips: 500 },
        { variant: 'cond-9', total_clicks: 0, unique_clicks: 0, unique_ips: 0 },
      ],
      no_variant: 0,
      not_recorded: 20,
      recorded_since: '2026-12-01',
    });
    api.conversions.routeSummary.mockResolvedValue([{ conversion: { id: 'c1', name: 'Purchase' }, summary: {} }]);
    api.conversions.stats.mockResolvedValue([
      { key: '_default', clicks: 500, convertingClicks: 40, conversions: 40, rate: 0.08, revenue: {} },
      { key: 'cond-0', clicks: 500, convertingClicks: 25, conversions: 25, rate: 0.05, revenue: {} },
    ]);
    render(<RouteVariants route={split} workspaceId="ws1" range="30d" />);
    await screen.findByText('Conversions');
    const rows = within(screen.getByRole('table', { name: 'Variants' })).getAllByRole('row').slice(1);
    expect(rows.map((r) => Array.from(within(r).getAllByRole('cell')).map((td) => td.textContent))).toEqual([
      ['Default · https://a.example', '500', '50%', '40', '8.0%'],
      ['https://b.example', '500', '50%', '25', '5.0%'],
      ['Removed branch (cond-9)', '0', '0%', '0', 'Unavailable'],
    ]);
    expect(screen.getByText(/20 clicks are not recorded: variants are recorded since Dec 1/)).toBeInTheDocument();
    expect(api.conversions.stats).toHaveBeenCalledWith('ws1', 'c1', 'variants', expect.objectContaining({ routeId: 'r1' }));
  });

  it('is absent for a route without conditional routing', () => {
    const { container } = render(<RouteVariants route={{ ...split, policy: 'Basic' }} workspaceId="ws1" range="7d" />);
    expect(container).toBeEmptyDOMElement();
    expect(api.clickstream.getVariantsStats).not.toHaveBeenCalled();
  });
});
