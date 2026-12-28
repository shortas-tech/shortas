import type { Mock } from 'vitest';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { apiService, RouteDto } from '../../services/api';
import {
  ActivityHeatmap,
  BrowserBars,
  DeviceBars,
  RouteVariants,
  TopDestinations,
  TrafficSources,
  activityGrid,
  sourceRows,
  variantLabel,
} from './ClickInsights';
import { clicksByDeviceType } from '../../utils/clickStats';
import { deviceTypeIcon } from '../UserAgentIcons';

vi.mock('../../services/api', () => ({
  apiService: {
    clickstream: {
      getActivityStats: vi.fn(),
      getSourcesStats: vi.fn(),
      getTopDestinations: vi.fn(),
      getVariantsStats: vi.fn(),
    },
    conversions: {
      routeSummary: vi.fn(),
      stats: vi.fn(),
    },
  },
}));

const api = apiService as unknown as {
  clickstream: Record<string, Mock>;
  conversions: Record<string, Mock>;
};

const source = (name: string, clicks: number) => ({
  source: name, total_clicks: clicks, unique_clicks: clicks, unique_ips: clicks,
});

const split: RouteDto = {
  id: 'r1',
  switch: '',
  link: 'go',
  dest: 'https://a.example',
  dest_format: '',
  code: 302,
  ttl: 0,
  status: 'Active',
  terminal: '',
  policy: { type: 'Conditional', conditions: [{ key: 'cond-0', condition: { rnd: { gt: 50 } }, dest: 'https://b.example' }] },
};

beforeEach(() => { vi.clearAllMocks(); });

/** 25 named sites, 100 down to 76 clicks, plus 30 direct and 40 from before recording. */
const manySources = () => {
  const named = Array.from({ length: 25 }, (_, i) => source(`site${i}.example`, 100 - i));
  return {
    named,
    stats: {
      sources: [source('_direct', 30), ...named],
      recorded_clicks: named.reduce((sum, s) => sum + s.total_clicks, 0) + 30,
      not_recorded: 40,
      recorded_since: '2026-12-01',
    },
  };
};

describe('sourceRows', () => {
  it('lists the largest sources, then Direct, then Other, without the unrecorded clicks', () => {
    const { named, stats } = manySources();
    const total = named.reduce((sum, s) => sum + s.total_clicks, 0);
    const sum = (n: number) => named.slice(0, n).reduce((s, x) => s + x.total_clicks, 0);
    for (const top of [5, 10]) {
      const rows = sourceRows(stats, top);
      expect(rows.map((r) => r.label)).toEqual([
        ...named.slice(0, top).map((s) => s.source),
        'Direct / unknown',
        'Other',
      ]);
      expect(rows.slice(top).map((r) => r.clicks)).toEqual([30, total - sum(top)]);
    }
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
    render(<ActivityHeatmap scope={{ workspaceId: 'ws1', routeId: 'r1' }} range="7d" />);
    const cell = await screen.findByRole('gridcell', { name: /^Mon 09:00/ });
    expect(cell).toHaveAttribute('data-clicks', '3');
    const tz = Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
    expect(api.clickstream.getActivityStats).toHaveBeenCalledWith('ws1', expect.objectContaining({ route_id: 'r1', tz }));
  });

  it('shows the clicks of the hour that is pointed at, focused or selected', async () => {
    api.clickstream.getActivityStats.mockResolvedValue([
      { weekday: 1, hour: 9, total_clicks: 3, unique_clicks: 3 },
      { weekday: 2, hour: 9, total_clicks: 1, unique_clicks: 1 },
    ]);
    render(<ActivityHeatmap scope={{ workspaceId: 'ws1', routeId: 'r1' }} range="7d" />);
    const cell = (name: RegExp) => screen.getByRole('gridcell', { name });
    const readout = await screen.findByTestId('heatmap-readout');
    expect(readout).toHaveTextContent('Point at or select an hour');

    fireEvent.mouseEnter(cell(/^Mon 09:00/));
    expect(readout).toHaveTextContent('Mon 09:00 · 3 clicks');
    fireEvent.mouseLeave(screen.getByRole('grid'));
    expect(readout).toHaveTextContent('Point at or select an hour');

    // A selected hour stays while nothing else is pointed at.
    fireEvent.click(cell(/^Mon 09:00/));
    expect(cell(/^Mon 09:00/)).toHaveAttribute('aria-selected', 'true');
    fireEvent.mouseEnter(cell(/^Sun 00:00/));
    expect(readout).toHaveTextContent('Sun 00:00 · 0 clicks');
    fireEvent.mouseLeave(screen.getByRole('grid'));
    expect(readout).toHaveTextContent('Mon 09:00 · 3 clicks');

    // Arrow keys move between hours, with one stop for Tab.
    fireEvent.keyDown(cell(/^Mon 09:00/), { key: 'ArrowDown' });
    expect(cell(/^Tue 09:00/)).toHaveFocus();
    expect(readout).toHaveTextContent('Tue 09:00 · 1 click');
    expect(screen.getAllByRole('gridcell').filter((c) => c.tabIndex === 0)).toEqual([cell(/^Tue 09:00/)]);
  });

  it('lists few sources whole and states unrecorded clicks below them', async () => {
    api.clickstream.getSourcesStats.mockResolvedValue({
      sources: [source('news.example.com', 50), source('blog.example.com', 20), source('_direct', 30)],
      recorded_clicks: 100,
      not_recorded: 40,
      recorded_since: '2026-12-03',
    });
    render(<TrafficSources scope={{ workspaceId: 'ws1' }} range="30d" />);
    const list = await screen.findByRole('list', { name: 'Traffic sources' });
    expect(within(list).getAllByRole('listitem').map((r) => r.textContent)).toEqual([
      'news.example.com5050%',
      'blog.example.com2020%',
      'Direct / unknown3030%',
    ]);
    expect(screen.queryByRole('button', { name: 'Show all' })).not.toBeInTheDocument();
    expect(screen.getByText('40 clicks have no recorded source, from before Dec 3.')).toBeInTheDocument();
  });

  it('shows five sources until asked for all', async () => {
    api.clickstream.getSourcesStats.mockResolvedValue(manySources().stats);
    render(<TrafficSources scope={{ workspaceId: 'ws1' }} range="30d" />);
    const list = await screen.findByRole('list', { name: 'Traffic sources' });
    // Each row's name carries its full label as a title.
    const labels = () =>
      within(screen.getByRole('list', { name: 'Traffic sources' }))
        .getAllByTitle(/./)
        .map((name) => name.getAttribute('title'));
    expect(within(list).getAllByRole('listitem')).toHaveLength(7);
    expect(labels().slice(4)).toEqual(['site4.example', 'Direct / unknown', 'Other']);

    fireEvent.click(screen.getByRole('button', { name: 'Show all' }));
    expect(labels()).toHaveLength(12);
    expect(labels().slice(9)).toEqual(['site9.example', 'Direct / unknown', 'Other']);

    fireEvent.click(screen.getByRole('button', { name: 'Show fewer' }));
    expect(labels()).toHaveLength(7);
  });

  it('lists devices as one bar per type, with its icon', () => {
    const device = (device_family: string, os_family: string, total_clicks: number) => ({
      device_family, os_family, total_clicks, unique_clicks: total_clicks,
    });
    const types = clicksByDeviceType([device('Mac', 'Mac OS X', 6), device('iPhone', 'iOS', 5), device('Pixel 8', 'Android', 4)]);
    render(<DeviceBars devices={types.map((t) => ({ label: t.name, clicks: t.clicks, icon: deviceTypeIcon(t.type) }))} />);
    const rows = within(screen.getByRole('list', { name: 'Devices' })).getAllByRole('listitem');
    expect(rows.map((r) => [r.textContent, r.querySelector('svg')?.getAttribute('data-icon')])).toEqual([
      ['Mobile960%', 'mobile'],
      ['Desktop640%', 'desktop'],
    ]);
  });

  it('lists browsers largest first, each with its mark', () => {
    render(<BrowserBars browsers={[{ browser: 'Firefox', clicks: 2 }, { browser: 'Chrome', clicks: 7 }, { browser: 'Safari', clicks: 0 }]} />);
    const rows = within(screen.getByRole('list', { name: 'Browsers' })).getAllByRole('listitem');
    expect(rows.map((r) => [r.textContent, r.querySelector('svg')?.getAttribute('data-icon')])).toEqual([
      ['Chrome778%', 'chrome'],
      ['Firefox222%', 'firefox'],
    ]);
  });

  it('hides top destinations of a route that sent clicks to one place', async () => {
    api.clickstream.getTopDestinations.mockResolvedValue([{ dest: 'https://a.example', total_clicks: 9, unique_visitors: 9 }]);
    const { container } = render(<TopDestinations scope={{ workspaceId: 'ws1', routeId: 'r1' }} range="7d" onlyIfSeveral />);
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
      { key: '_default', clicks: 500, converting_clicks: 40, conversions: 40, rate: 0.08, revenue: {} },
      { key: 'cond-0', clicks: 500, converting_clicks: 25, conversions: 25, rate: 0.05, revenue: {} },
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
    expect(api.conversions.stats).toHaveBeenCalledWith('ws1', 'c1', 'variants', expect.objectContaining({ route_id: 'r1' }));
  });

  it('is absent for a route without conditional routing', () => {
    const { container } = render(<RouteVariants route={{ ...split, policy: 'Basic' }} workspaceId="ws1" range="7d" />);
    expect(container).toBeEmptyDOMElement();
    expect(api.clickstream.getVariantsStats).not.toHaveBeenCalled();
  });
});
