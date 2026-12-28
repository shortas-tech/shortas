import type { Mock } from 'vitest';
import React from 'react';
import { render, screen, fireEvent, waitFor, within } from '@testing-library/react';
import ConversionAnalytics from './ConversionAnalytics';
import { formatChange, formatDuration, formatRate, periodDates, sortRows } from './analyticsFormat';
import {
  apiService,
  BreakdownRow,
  ConversionDto,
  ConversionFunnel,
  ConversionSummary,
  ConversionTimeseries,
} from '../../services/api';

// Recharts measures its container, which is 0x0 in jsdom.
vi.mock('recharts', async () => {
  const actual = await vi.importActual<typeof import('recharts')>('recharts');
  const R = await vi.importActual<typeof import('react')>('react');
  return {
    ...actual,
    ResponsiveContainer: ({ children }: any) => <div>{R.cloneElement(children, { width: 600, height: 220 })}</div>,
  };
});

vi.mock('../WorldMap', () => ({ __esModule: true, default: () => <div data-testid="world-map" /> }));

vi.mock('../../services/api', () => ({
  apiService: {
    conversions: { stats: vi.fn() },
    routes: { list: vi.fn() },
  },
}));

const stats = apiService.conversions.stats as Mock;
const routesList = apiService.routes.list as Mock;

const conversion = (change: Partial<ConversionDto> = {}): ConversionDto => ({
  id: 'c1',
  workspace_id: 'w1',
  name: 'Purchase',
  status: 'Active',
  version: 1,
  public_key: 'pk',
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
    { key: 'view', name: 'Viewed' },
    { key: 'cart', name: 'Added to cart' },
    { key: 'purchase', name: 'Purchased' },
  ],
  ...change,
} as ConversionDto);

const figures = (change = {}) => ({
  conversions: 64,
  clicks: 1000,
  converting_clicks: 60,
  rate: 0.06,
  currencies: [
    { currency: 'EUR', conversions: 60, net_revenue: '2911', average_value: '48.5167', revenue_per_click: '2.911' },
    { currency: 'USD', conversions: 4, net_revenue: '100', average_value: '25', revenue_per_click: '0.1' },
  ],
  unattributed: 7,
  ...change,
});

const summary = (change: Partial<ConversionSummary> = {}): ConversionSummary => ({
  current: figures(),
  previous: figures({ conversions: 32, clicks: 800, rate: 0.04 }),
  incomplete_from: '2026-03-28',
  ...change,
});

const timeseries: ConversionTimeseries = {
  incomplete_from: '2026-03-29',
  days: ['2026-03-27', '2026-03-28', '2026-03-29', '2026-03-30'].map((date, i) => ({
    date,
    conversions: i,
    revenue: { EUR: String(i * 10) },
    clicks: 10,
    converting_clicks: i,
    rate: i / 10,
    incomplete: i >= 2,
  })),
};

const funnel: ConversionFunnel = {
  stages: [
    { step: '', clicks: 1000, observed: 1000, completion: null, median_ms: null, timed_clicks: 0 },
    { step: 'view', clicks: 420, observed: 408, completion: 0.42, median_ms: 240_000, timed_clicks: 408 },
    { step: 'cart', clicks: 180, observed: 180, completion: 180 / 420, median_ms: 4_200_000, timed_clicks: 170 },
    { step: 'purchase', clicks: 64, observed: 64, completion: 64 / 180, median_ms: null, timed_clicks: 3 },
  ],
};

const row = (key: string, conversions: number, eur: string, clicks: number | null = 100): BreakdownRow => ({
  key,
  clicks,
  converting_clicks: conversions,
  conversions,
  rate: clicks ? conversions / clicks : null,
  revenue: { EUR: eur },
});

const DATA: Record<string, unknown> = {
  summary: summary(),
  timeseries,
  funnel,
  'time-to-convert': [{ bucket: '<1h', clicks: 3 }, { bucket: '1-24h', clicks: 5 }],
  routes: [row('r1', 10, '50'), row('r2', 4, '400'), row('r3', 7, '70')],
  geographic: [row('DE', 12, '100')],
  devices: [row('Mac', 9, '90'), row('iPhone', 3, '30')],
  browsers: [row('Safari', 12, '120')],
  sources: [row('browser', 24, '0', null), row('server', 82, '0', null)],
};

const respond = (overrides: Record<string, unknown> = {}) =>
  stats.mockImplementation(async (_w: string, _c: string, kind: string) => ({ ...DATA, ...overrides })[kind]);

beforeEach(() => {
  vi.clearAllMocks();
  respond();
  routesList.mockResolvedValue({ data: [{ id: 'r1', link: 'go.example/a' }, { id: 'r2', link: 'go.example/b' }], pagination: {} });
});

const show = async (c = conversion()) => {
  render(<ConversionAnalytics conversion={c} />);
  await screen.findByText('Conversion rate', { selector: '.figure-label' });
};

// A toolbar or filter field's dropdown trigger, found by the field's label.
const field = (label: string) =>
  within(screen.getByText(label, { selector: '.cva-field > span' }).closest('label') as HTMLElement).getByRole('button');
const menu = () => document.querySelector('.app-select-menu') as HTMLElement;
const pick = (label: string, option: string) => {
  fireEvent.click(field(label));
  fireEvent.click(within(menu()).getByText(option));
};
const panel = () => document.getElementById('cva-filters') as HTMLElement;

const tile = (label: string) => screen.getByText(label, { selector: '.figure-label' }).closest('.figure') as HTMLElement;

describe('key figures', () => {
  test('show each figure with its change from the previous period', async () => {
    await show();
    expect(within(tile('Conversions')).getByText('64')).toBeInTheDocument();
    expect(within(tile('Conversions')).getByText('+100% vs prior 30d')).toBeInTheDocument();
    expect(within(tile('Conversion rate')).getByText('6.0%')).toBeInTheDocument();
    expect(within(tile('Conversion rate')).getByText('60 of 1,000 clicks')).toBeInTheDocument();
    expect(within(tile('Net revenue (EUR)')).getByText('€2,911.00')).toBeInTheDocument();
    expect(within(tile('Average value')).getByText('€48.52')).toBeInTheDocument();
    expect(within(tile('Revenue per click')).getByText('€2.91')).toBeInTheDocument();
    expect(screen.getByText(/7 unattributed events/)).toBeInTheDocument();
  });

  test('asks for the last 30 UTC days by default', async () => {
    await show();
    const params = stats.mock.calls.find((c) => c[2] === 'summary')![3];
    expect(params).toEqual(periodDates(30));
  });

  test('no data: the rate is unavailable, not zero, and no change is claimed', async () => {
    const empty = figures({ conversions: 0, clicks: 0, converting_clicks: 0, rate: null, currencies: [], unattributed: 0 });
    respond({ summary: summary({ current: empty, previous: empty }) });
    await show();
    expect(within(tile('Conversion rate')).getByText('Unavailable')).toBeInTheDocument();
    expect(within(tile('Conversion rate')).getByText('No trackable clicks in this period')).toBeInTheDocument();
    expect(within(tile('Conversions')).getByText('No earlier data')).toBeInTheDocument();
    expect(screen.queryByText(/unattributed/)).not.toBeInTheDocument();
  });

  test('revenue is shown per currency, never added', async () => {
    await show();
    expect(field('Currency')).toHaveTextContent('EUR');
    pick('Currency', 'USD');
    expect(within(tile('Net revenue (USD)')).getByText('$100.00')).toBeInTheDocument();
    expect(screen.queryByText('€3,011.00')).not.toBeInTheDocument();
  });

  test('a filter applies to every request and hides the unattributed count', async () => {
    await show();
    respond({ summary: summary({ current: figures({ unattributed: null }) }) });
    fireEvent.click(screen.getByRole('button', { name: 'Filters' }));
    expect(field('Country')).toHaveTextContent('All countries');
    fireEvent.click(field('Country'));
    fireEvent.mouseDown(within(menu()).getByText('Germany'));
    fireEvent.click(within(menu()).getByText('Germany'));
    await waitFor(() => expect(stats.mock.calls.filter((c) => c[3].country === 'DE')).toHaveLength(9));
    await waitFor(() => expect(screen.queryByText(/unattributed/)).not.toBeInTheDocument());
    // Picking a value keeps the panel open, so several filters can be set.
    expect(panel()).toBeVisible();
    expect(field('Country')).toHaveTextContent('Germany');
    expect(screen.getByRole('button', { name: /Filters \(1\)/ })).toBeInTheDocument();
  });

  test('the filters panel closes on an outside click or Escape and keeps the filters', async () => {
    await show();
    const toggle = screen.getByRole('button', { name: 'Filters' });
    fireEvent.click(toggle);
    pick('Device', 'iPhone');
    await waitFor(() => expect(stats.mock.calls.some((c) => c[3].device === 'iPhone')).toBe(true));
    fireEvent.mouseDown(document.body);
    expect(panel()).not.toBeVisible();
    expect(screen.getByRole('button', { name: /Filters \(1\)/ })).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /Filters/ }));
    expect(panel()).toBeVisible();
    // The first Escape closes an open dropdown, the next one the panel.
    fireEvent.click(field('Browser'));
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(menu()).toBeNull();
    expect(panel()).toBeVisible();
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(panel()).not.toBeVisible();
    expect(screen.getByRole('button', { name: /Filters/ })).toHaveFocus();
  });

  test('the route filter searches the workspace on the server', async () => {
    await show();
    routesList.mockResolvedValue({ data: [{ id: 'r9', link: 'go.example/far' }], pagination: {} });
    fireEvent.click(screen.getByRole('button', { name: 'Filters' }));
    fireEvent.click(field('Route'));
    const search = within(menu()).getByRole('searchbox', { name: 'Search routes' });
    fireEvent.change(search, { target: { value: 'far' } });
    expect(await within(menu()).findByText('go.example/far')).toBeInTheDocument();
    expect(within(menu()).queryByText('go.example/a')).toBeNull();
    expect(routesList).toHaveBeenLastCalledWith('w1', expect.objectContaining({ search: 'far' }));
    fireEvent.keyDown(search, { key: 'Enter' });
    await waitFor(() => expect(stats.mock.calls.some((c) => c[3].route_id === 'r9')).toBe(true));
    expect(panel()).toBeVisible();
    expect(field('Route')).toHaveTextContent('go.example/far');
  });

  test('a route search is limited to the conversion\'s routes', async () => {
    await show(conversion({ route_ids: ['r1', 'r2'] }));
    routesList.mockResolvedValue({ data: [{ id: 'r1', link: 'go.example/a' }, { id: 'r7', link: 'go.example/other' }], pagination: {} });
    fireEvent.click(screen.getByRole('button', { name: 'Filters' }));
    fireEvent.click(field('Route'));
    fireEvent.change(within(menu()).getByRole('searchbox'), { target: { value: 'go' } });
    await waitFor(() =>
      expect(routesList).toHaveBeenLastCalledWith('w1', expect.objectContaining({ search: 'go', ids: ['r1', 'r2'] }))
    );
    // Default choices (with "All routes") are replaced by the search results.
    await waitFor(() => expect(within(menu()).queryByText('All routes')).toBeNull());
    expect(within(menu()).getByText('go.example/a')).toBeInTheDocument();
    expect(within(menu()).queryByText('go.example/other')).toBeNull();
  });

  test('route names are looked up by ID, however many routes the workspace has', async () => {
    const many = Array.from({ length: 150 }, (_, i) => row(`id${i}`, 1, '1'));
    routesList.mockImplementation(async (_workspace: string, { ids }: { ids: string[] }) => ({
      data: ids.map((id) => ({ id, link: `go.example/${id}` })),
      pagination: {},
    }));
    respond({ routes: many });
    await show();
    await screen.findByText('go.example/id149');
    const batches = routesList.mock.calls.map((c) => c[1].ids);
    expect(batches.map((b: string[]) => b.length)).toEqual([100, 50]);
  });

  test('Clear removes every filter', async () => {
    await show();
    fireEvent.click(screen.getByRole('button', { name: 'Filters' }));
    pick('Country', 'Germany');
    pick('Device', 'iPhone');
    expect(await screen.findByRole('button', { name: /Filters \(2\)/ })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Clear' }));
    expect(screen.getByRole('button', { name: 'Filters' })).toBeInTheDocument();
    expect(field('Country')).toHaveTextContent('All countries');
  });

  test('filters are hidden until the Filters button opens them', async () => {
    await show();
    const toggle = screen.getByRole('button', { name: 'Filters' });
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    expect(panel()).not.toBeVisible();
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
    expect(screen.getByRole('dialog', { name: 'Filters' })).toBeVisible();
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    expect(panel()).not.toBeVisible();
  });

  test('drafts explain that analytics start on activation', async () => {
    render(<ConversionAnalytics conversion={conversion({ status: 'Draft' })} />);
    expect(screen.getByText(/start once the conversion is activated/)).toBeInTheDocument();
    expect(stats).not.toHaveBeenCalled();
  });
});

describe('trends', () => {
  test('each measure has a chart of its own, with one y-axis', async () => {
    await show();
    for (const title of ['Conversions', 'Conversion rate', 'Net revenue (EUR)']) {
      const card = screen.getByRole('region', { name: title });
      await waitFor(() => expect(card.querySelectorAll('.recharts-yAxis')).toHaveLength(1));
    }
  });

  test('incomplete dates are marked and explained', async () => {
    await show();
    const card = screen.getByRole('region', { name: 'Conversion rate' });
    expect(within(card).getByText(/Dotted from Mar 29: those clicks can still convert/)).toBeInTheDocument();
    await waitFor(() => expect(card.querySelectorAll('path[stroke-dasharray="4 4"]').length).toBeGreaterThan(0));
  });
});

describe('funnel', () => {
  test('starts at trackable clicks and shows completion and median time', async () => {
    await show();
    const rows = within(screen.getByRole('region', { name: 'Funnel' })).getAllByRole('listitem');
    expect(rows.map((r) => r.querySelector('.cva-funnel-name')!.textContent)).toEqual([
      'Trackable clicks', 'Viewed', 'Added to cart', 'Purchased',
    ]);
    expect(rows[1]).toHaveTextContent('420 · 42%');
    expect(rows[1]).toHaveTextContent('median 4m');
    expect(rows[2]).toHaveTextContent('median 1h 10m');
  });

  test('the tooltip separates observed and inferred clicks', async () => {
    await show();
    const view = within(screen.getByRole('region', { name: 'Funnel' })).getAllByRole('listitem')[1];
    expect(within(view).getByRole('tooltip')).toHaveTextContent('Observed 408 · Inferred 12');
    expect(view).toHaveTextContent('12 inferred');
    expect(view).toHaveAttribute('aria-label', 'Viewed: 420 clicks: 408 observed, 12 inferred');
  });

  test('a dash stands in for a median of fewer than 5 clicks', async () => {
    await show();
    const purchase = within(screen.getByRole('region', { name: 'Funnel' })).getAllByRole('listitem')[3];
    expect(purchase).toHaveTextContent('median –');
  });
});

describe('breakdowns', () => {
  test('routes sort by revenue in the selected currency, with route names', async () => {
    await show();
    const table = within(screen.getByRole('region', { name: 'Routes' })).getByRole('table');
    const names = () => within(table).getAllByRole('row').slice(1).map((r) => r.querySelector('td')!.textContent);
    await waitFor(() => expect(names()).toEqual(['go.example/a', 'r3', 'go.example/b']));
    fireEvent.click(within(table).getByRole('button', { name: 'Revenue (EUR)' }));
    expect(names()).toEqual(['go.example/b', 'r3', 'go.example/a']);
    expect(within(table).getByRole('columnheader', { name: /Revenue/ })).toHaveAttribute('aria-sort', 'descending');
    fireEvent.click(within(table).getByRole('button', { name: 'Revenue (EUR)' }));
    expect(names()).toEqual(['go.example/a', 'r3', 'go.example/b']);
  });

  test('sources show both values as text', async () => {
    await show();
    const card = screen.getByRole('region', { name: 'Source' });
    expect(card).toHaveTextContent('Browser 24 (23%)');
    expect(card).toHaveTextContent('Server 82 (77%)');
  });

  test('values the pipeline could not tell read as Unknown', async () => {
    respond({ geographic: [row('_unknown', 3, '30')], devices: [row('_unknown', 2, '20')] });
    await show();
    expect(within(screen.getByRole('region', { name: 'Countries' })).getByText('Unknown')).toBeInTheDocument();
    expect(within(screen.getByRole('region', { name: 'Devices' })).getByText('Unknown')).toBeInTheDocument();
    expect(screen.queryByText('_unknown')).not.toBeInTheDocument();
  });

  test('empty breakdowns say so', async () => {
    respond({ routes: [], geographic: [], devices: [], browsers: [], sources: [], 'time-to-convert': [{ bucket: '<1h', clicks: 0 }] });
    await show();
    for (const title of ['Routes', 'Countries', 'Devices', 'Browsers', 'Source', 'Time to convert']) {
      expect(within(screen.getByRole('region', { name: title })).getAllByText('No conversions in this period.').length).toBeGreaterThan(0);
    }
  });
});

describe('formatting', () => {
  test('durations', () => {
    expect(formatDuration(45_000)).toBe('45s');
    expect(formatDuration(240_000)).toBe('4m');
    expect(formatDuration(3_600_000)).toBe('1h');
    expect(formatDuration(4_200_000)).toBe('1h 10m');
    expect(formatDuration(2 * 86_400_000 + 3 * 3_600_000)).toBe('2d 3h');
  });

  test('rates and changes', () => {
    expect(formatRate(null)).toBe('Unavailable');
    expect(formatRate(0.064)).toBe('6.4%');
    expect(formatRate(0.42)).toBe('42%');
    expect(formatChange(5, 0, '30d').text).toBe('No earlier data');
    expect(formatChange(5, null, '30d').text).toBe('No earlier data');
    expect(formatChange(4, 2, '7d')).toEqual({ text: '+100% vs prior 7d', mod: 'positive' });
  });

  test('periods end today, in UTC', () => {
    expect(periodDates(30, new Date('2026-03-30T23:30:00Z'))).toEqual({ from: '2026-03-01', to: '2026-03-30' });
  });

  test('sorting keeps ties in name order', () => {
    const rows = [row('b', 1, '5'), row('a', 1, '5'), row('c', 2, '1')];
    expect(sortRows(rows, 'conversions', 'EUR').map((r) => r.key)).toEqual(['c', 'a', 'b']);
    expect(sortRows(rows, 'revenue', 'EUR', false).map((r) => r.key)).toEqual(['c', 'a', 'b']);
  });
});
