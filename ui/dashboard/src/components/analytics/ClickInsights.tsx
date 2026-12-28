import React, { useEffect, useRef, useState } from 'react';
import {
  Ghost,
  Globe,
  Link2,
  LucideIcon,
  MessageCircle,
  MessagesSquare,
  Music2,
  Navigation,
  Pin,
  Share2,
} from 'lucide-react';
import {
  apiService,
  ActivityCellDto,
  BreakdownRow,
  ConversionSummaryItem,
  RouteDto,
  SourcesStatsDto,
  TopDestinationDto,
  VariantsStatsDto,
} from '../../services/api';
import { formatRate, periodDates, shortDate } from '../conversions/analyticsFormat';
import { Facebook, Instagram, Linkedin, Twitter } from '../BrandIcons';
import { browserIcon, UserAgentIcon } from '../UserAgentIcons';
import LedgerSection from '../LedgerSection';
import './ClickInsights.css';

/** The periods the Dashboard and route analytics offer. */
export type StatsRange = '24h' | '7d' | '30d' | '90d' | string;

/**
 * The UTC days of a range, counted like the pages' other click figures: from
 * the same time `range` ago until now.
 */
export function statsPeriod(range: StatsRange, now = new Date()): { from: string; to: string } {
  const start = new Date(now.getTime());
  switch (range) {
    case '24h': start.setHours(start.getHours() - 24); break;
    case '30d': start.setDate(start.getDate() - 30); break;
    case '90d': start.setDate(start.getDate() - 90); break;
    default: start.setDate(start.getDate() - 7);
  }
  return { from: start.toISOString().slice(0, 10), to: now.toISOString().slice(0, 10) };
}

/** Which clicks: a workspace's, or those of one of its routes. */
export interface StatsScope {
  workspaceId: string;
  routeId?: string | null;
}

const scopeParams = (scope: StatsScope, range: StatsRange) => ({
  ...statsPeriod(range),
  route_id: scope.routeId ?? undefined,
});

/** Loads `load` whenever `deps` change; the previous value stays while the next loads. */
function useLoad<T>(load: () => Promise<T>, deps: React.DependencyList) {
  const [state, setState] = useState<{ data: T | null; failed: boolean; loading: boolean }>({
    data: null,
    failed: false,
    loading: true,
  });
  useEffect(() => {
    let current = true;
    setState((s) => ({ ...s, loading: true }));
    load()
      .then((data) => current && setState({ data, failed: false, loading: false }))
      .catch(() => current && setState({ data: null, failed: true, loading: false }));
    return () => {
      current = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
  return state;
}

const Empty: React.FC<{ text: string }> = ({ text }) => <p className="ledger-empty">{text}</p>;

const Unavailable: React.FC<{ what: string }> = ({ what }) => (
  <div className="ci-unavailable" role="status">{what} could not be loaded.</div>
);

// ---------------------------------------------------------------------------
// Activity heatmap
// ---------------------------------------------------------------------------

const WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

/** The browser's IANA time zone, or UTC when it has none. */
export const browserTimeZone = (): string => {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
  } catch {
    return 'UTC';
  }
};

/** Clicks per weekday (rows, Monday first) and hour (columns). */
export function activityGrid(cells: ActivityCellDto[]): { grid: number[][]; max: number } {
  const grid = WEEKDAYS.map(() => new Array<number>(24).fill(0));
  let max = 0;
  for (const c of cells) {
    if (c.weekday < 1 || c.weekday > 7 || c.hour < 0 || c.hour > 23) continue;
    grid[c.weekday - 1][c.hour] += c.total_clicks;
    max = Math.max(max, grid[c.weekday - 1][c.hour]);
  }
  return { grid, max };
}

/** The clicks of each hour of the week. Pointing at or selecting an hour shows its count below. */
const HeatmapGrid: React.FC<{ grid: number[][]; max: number; tz: string }> = ({ grid, max, tz }) => {
  const [pointed, setPointed] = useState<[number, number] | null>(null);
  const [selected, setSelected] = useState<[number, number] | null>(null);
  // The one cell Tab stops at; the arrow keys move it.
  const [tabStop, setTabStop] = useState<[number, number]>([0, 0]);
  const cells = useRef<Record<string, HTMLButtonElement | null>>({});

  const describe = ([day, hour]: [number, number]) => {
    const clicks = grid[day][hour];
    return `${WEEKDAYS[day]} ${String(hour).padStart(2, '0')}:00 · ${clicks.toLocaleString()} click${clicks === 1 ? '' : 's'}`;
  };
  const is = (cell: [number, number] | null, day: number, hour: number) => cell?.[0] === day && cell[1] === hour;

  const onKeyDown = (e: React.KeyboardEvent, day: number, hour: number) => {
    const target: Record<string, [number, number]> = {
      ArrowUp: [day - 1, hour],
      ArrowDown: [day + 1, hour],
      ArrowLeft: [day, hour - 1],
      ArrowRight: [day, hour + 1],
      Home: [day, 0],
      End: [day, 23],
    };
    const next = target[e.key];
    if (!next) return;
    e.preventDefault();
    cells.current[next.join()]?.focus();
  };

  const shown = pointed ?? selected;
  return (
    <>
      <div className="ci-heatmap" role="grid" aria-label={`Clicks by weekday and hour, ${tz}`} onMouseLeave={() => setPointed(null)}>
        <div className="ci-heatmap-row" role="row">
          <span className="ci-heatmap-day" />
          {grid[0].map((_, hour) => (
            <span key={hour} className="ci-heatmap-hour" role="columnheader">
              {hour % 3 === 0 ? hour : ''}
            </span>
          ))}
        </div>
        {grid.map((hours, day) => (
          <div key={WEEKDAYS[day]} className="ci-heatmap-row" role="row">
            <span className="ci-heatmap-day" role="rowheader">{WEEKDAYS[day]}</span>
            {hours.map((clicks, hour) => (
              <button
                key={hour}
                ref={(el) => { cells.current[`${day},${hour}`] = el; }}
                type="button"
                role="gridcell"
                className="ci-heatmap-cell"
                data-clicks={clicks}
                aria-label={describe([day, hour])}
                aria-selected={is(selected, day, hour)}
                tabIndex={is(tabStop, day, hour) ? 0 : -1}
                style={{ '--level': clicks > 0 ? 0.15 + 0.85 * (clicks / max) : 0 } as React.CSSProperties}
                onMouseEnter={() => setPointed([day, hour])}
                onFocus={() => {
                  setTabStop([day, hour]);
                  setPointed([day, hour]);
                }}
                onBlur={() => setPointed(null)}
                onClick={() => setSelected(is(selected, day, hour) ? null : [day, hour])}
                onKeyDown={(e) => onKeyDown(e, day, hour)}
              />
            ))}
          </div>
        ))}
      </div>
      <div className="ci-heatmap-foot">
        <span className={`ci-heatmap-readout${shown ? ' on' : ''}`} data-testid="heatmap-readout">
          {shown ? describe(shown) : 'Point at or select an hour to see its clicks'}
        </span>
        <span className="ci-heatmap-legend" aria-hidden="true">
          <span>Less</span>
          {[0, 0.25, 0.5, 0.75, 1].map((level) => (
            <span key={level} className="ci-heatmap-swatch" style={{ '--level': level } as React.CSSProperties} />
          ))}
          <span>More</span>
        </span>
      </div>
    </>
  );
};

export const ActivityHeatmap: React.FC<{ scope: StatsScope; range: StatsRange; refreshKey?: number }> = ({
  scope,
  range,
  refreshKey,
}) => {
  const { data, failed, loading } = useLoad(async () => {
    const tz = browserTimeZone();
    const params = scopeParams(scope, range);
    try {
      return { tz, cells: await apiService.clickstream.getActivityStats(scope.workspaceId, { ...params, tz }) };
    } catch (err: any) {
      // A zone the server doesn't know: show UTC rather than nothing.
      if (err?.response?.status !== 400 || tz === 'UTC') throw err;
      return { tz: 'UTC', cells: await apiService.clickstream.getActivityStats(scope.workspaceId, { ...params, tz: 'UTC' }) };
    }
  }, [scope.workspaceId, scope.routeId, range, refreshKey]);

  let body: React.ReactNode;
  if (failed) body = <Unavailable what="Activity" />;
  else if (!data) body = <div className="ci-loading">Loading…</div>;
  else {
    const { grid, max } = activityGrid(data.cells);
    body = max === 0 ? (
      <Empty text="No clicks in this period" />
    ) : (
      <HeatmapGrid grid={grid} max={max} tz={data.tz} />
    );
  }
  return (
    <LedgerSection
      title="Activity"
      summary={`Clicks by weekday and hour${data ? `, ${data.tz} time` : ''}`}
      label="Activity"
      busy={loading && !!data}
    >
      {body}
    </LedgerSection>
  );
};

// ---------------------------------------------------------------------------
// Traffic sources
// ---------------------------------------------------------------------------

export const DIRECT = '_direct';

/** In-app browsers the tracker recognises, by slug. */
const IN_APP: Record<string, { label: string; icon: LucideIcon }> = {
  instagram: { label: 'Instagram', icon: Instagram },
  facebook: { label: 'Facebook', icon: Facebook },
  messenger: { label: 'Messenger', icon: MessageCircle },
  tiktok: { label: 'TikTok', icon: Music2 },
  linkedin: { label: 'LinkedIn', icon: Linkedin },
  snapchat: { label: 'Snapchat', icon: Ghost },
  twitter: { label: 'X (Twitter)', icon: Twitter },
  line: { label: 'LINE', icon: MessagesSquare },
  pinterest: { label: 'Pinterest', icon: Pin },
  wechat: { label: 'WeChat', icon: MessagesSquare },
};

/** How a source is named and drawn. */
export function sourceLabel(source: string): { label: string; icon: LucideIcon; inApp: boolean } {
  if (source === DIRECT) return { label: 'Direct / unknown', icon: Navigation, inApp: false };
  if (source.startsWith('app:')) {
    const slug = source.slice(4);
    const known = IN_APP[slug];
    return { label: known?.label ?? slug, icon: known?.icon ?? Share2, inApp: true };
  }
  return { label: source, icon: Link2, inApp: false };
}

/** An icon a bar list can draw: lucide's, or the user-agent marks. */
export type BarIcon = LucideIcon | UserAgentIcon;

/** One row of a bar list. */
export interface BarRow {
  key: string;
  label: string;
  icon: BarIcon;
  clicks: number;
  /** Other, drawn apart from the named entries. */
  group?: 'other';
  note?: string;
}

export type SourceRow = BarRow;

/** Sources shown until the list is expanded, and when it is. */
export const SOURCES_COLLAPSED = 5;
export const SOURCES_EXPANDED = 10;

/** Named sources, Direct not counted. */
export const namedSourceCount = (stats: SourcesStatsDto): number =>
  stats.sources.filter((s) => s.source !== DIRECT).length;

/**
 * The `top` largest sources, then Direct, then Other with every remaining
 * recorded click, each only when it has clicks. Clicks from before sources
 * were recorded are not a row: see `stats.not_recorded`.
 */
export function sourceRows(stats: SourcesStatsDto, top = SOURCES_EXPANDED): SourceRow[] {
  const named = stats.sources.filter((s) => s.source !== DIRECT);
  const direct = stats.sources.find((s) => s.source === DIRECT)?.total_clicks ?? 0;
  const listed = named.slice(0, top);
  const rows: SourceRow[] = listed.map((s) => {
    const { label, icon, inApp } = sourceLabel(s.source);
    return { key: s.source, label, icon, clicks: s.total_clicks, note: inApp ? 'in-app browser' : undefined };
  });
  if (direct > 0) {
    const { label, icon } = sourceLabel(DIRECT);
    rows.push({ key: DIRECT, label, icon, clicks: direct });
  }
  const other = stats.recorded_clicks - direct - listed.reduce((sum, s) => sum + s.total_clicks, 0);
  if (other > 0) rows.push({ key: '_other', label: 'Other', icon: Globe, clicks: other, group: 'other' });
  return rows;
}

export const BarList: React.FC<{ rows: BarRow[]; label: string }> = ({ rows, label }) => {
  const total = rows.reduce((sum, r) => sum + r.clicks, 0);
  const max = Math.max(1, ...rows.map((r) => r.clicks));
  return (
    <div className="ci-bars" role="list" aria-label={label}>
      {rows.map((r) => {
        const Icon = r.icon;
        const pct = total > 0 ? (r.clicks / total) * 100 : 0;
        return (
          <div key={r.key} className={`ci-bar-row${r.group ? ` ci-${r.group}` : ''}`} role="listitem">
            <span className="ci-bar-icon" aria-hidden="true"><Icon size={14} /></span>
            <span className="ci-bar-name" title={r.label}>
              {r.label}
              {r.note && <span className="ci-bar-note"> · {r.note}</span>}
            </span>
            <div className="ci-bar">
              <div className="ci-bar-fill" style={{ width: `${(r.clicks / max) * 100}%` }} />
            </div>
            <span className="ci-bar-value">{r.clicks.toLocaleString()}</span>
            <span className="ci-bar-pct">{pct < 1 && pct > 0 ? '<1' : Math.round(pct)}%</span>
          </div>
        );
      })}
    </div>
  );
};

export const TrafficSources: React.FC<{ scope: StatsScope; range: StatsRange; refreshKey?: number }> = ({
  scope,
  range,
  refreshKey,
}) => {
  // All sources up to the server's cap, so Direct and Other are exact.
  const { data, failed, loading } = useLoad(
    () => apiService.clickstream.getSourcesStats(scope.workspaceId, { ...scopeParams(scope, range), limit: 100 }),
    [scope.workspaceId, scope.routeId, range, refreshKey]
  );
  const [expanded, setExpanded] = useState(false);
  useEffect(() => setExpanded(false), [scope.workspaceId, scope.routeId, range]);

  const expandable = !!data && namedSourceCount(data) > SOURCES_COLLAPSED;
  const rows = data ? sourceRows(data, expanded ? SOURCES_EXPANDED : SOURCES_COLLAPSED) : [];
  const notRecorded = data?.not_recorded ?? 0;
  return (
    <LedgerSection
      title="Traffic Sources"
      summary="Where clicks came from"
      label="Traffic sources"
      busy={loading && !!data}
    >
      {failed ? (
        <Unavailable what="Traffic sources" />
      ) : !data ? (
        <div className="ci-loading">Loading…</div>
      ) : rows.length === 0 && notRecorded === 0 ? (
        <Empty text="No clicks in this period" />
      ) : (
        <>
          {rows.length > 0 && <BarList rows={rows} label="Traffic sources" />}
          {expandable && (
            <button type="button" className="ci-more link-btn" aria-expanded={expanded} onClick={() => setExpanded((e) => !e)}>
              {expanded ? 'Show fewer' : 'Show all'}
            </button>
          )}
          {notRecorded > 0 && (
            <p className="ci-footnote">
              {notRecorded.toLocaleString()} {notRecorded === 1 ? 'click has' : 'clicks have'} no recorded source
              {data.recorded_since ? `, from before ${shortDate(data.recorded_since)}` : ''}.
            </p>
          )}
        </>
      )}
    </LedgerSection>
  );
};

// ---------------------------------------------------------------------------
// Devices and browsers
// ---------------------------------------------------------------------------

/** A breakdown the page has already loaded, as a section with a bar list, largest first. */
const BreakdownBars: React.FC<{
  title: string;
  summary: string;
  rows: BarRow[] | null;
  busy?: boolean;
}> = ({ title, summary, rows, busy }) => {
  const sorted = rows ? [...rows].filter((r) => r.clicks > 0).sort((a, b) => b.clicks - a.clicks) : null;
  return (
    <LedgerSection title={title} summary={summary} label={title} busy={busy}>
      {!sorted ? (
        <div className="ci-loading">Loading…</div>
      ) : sorted.length === 0 ? (
        <Empty text="No clicks in this period" />
      ) : (
        <BarList rows={sorted} label={title} />
      )}
    </LedgerSection>
  );
};

/** Clicks per device, each row with its icon. `null` while loading. */
export const DeviceBars: React.FC<{
  devices: { label: string; clicks: number; icon: BarIcon }[] | null;
  desc?: string;
  busy?: boolean;
}> = ({ devices, desc = 'By device type', busy }) => (
  <BreakdownBars
    title="Devices"
    summary={desc}
    busy={busy}
    rows={devices?.map((d) => ({ key: d.label, label: d.label, icon: d.icon, clicks: d.clicks })) ?? null}
  />
);

/** Clicks per browser, each with its browser's mark. `null` while loading. */
export const BrowserBars: React.FC<{ browsers: { browser: string; clicks: number }[] | null; busy?: boolean }> = ({
  browsers,
  busy,
}) => (
  <BreakdownBars
    title="Browsers"
    summary="By browser"
    busy={busy}
    rows={browsers?.map((b) => ({ key: b.browser, label: b.browser, icon: browserIcon(b.browser), clicks: b.clicks })) ?? null}
  />
);

// ---------------------------------------------------------------------------
// Top destinations
// ---------------------------------------------------------------------------

/**
 * The destinations clicks were sent to, largest first. With `onlyIfSeveral`
 * (route analytics) nothing is shown unless there was more than one.
 */
export const TopDestinations: React.FC<{
  scope: StatsScope;
  range: StatsRange;
  refreshKey?: number;
  onlyIfSeveral?: boolean;
}> = ({ scope, range, refreshKey, onlyIfSeveral }) => {
  const { data, failed, loading } = useLoad<TopDestinationDto[]>(
    () => apiService.clickstream.getTopDestinations(scope.workspaceId, { ...scopeParams(scope, range), limit: 10 }),
    [scope.workspaceId, scope.routeId, range, refreshKey]
  );
  if (onlyIfSeveral && (failed || !data || data.length < 2)) return null;
  return (
    <LedgerSection
      title="Top Destinations"
      summary="Where clicks were sent"
      label="Top destinations"
      busy={loading && !!data}
    >
      {failed ? (
        <Unavailable what="Destinations" />
      ) : !data ? (
        <div className="ci-loading">Loading…</div>
      ) : data.length === 0 ? (
        <Empty text="No clicks in this period" />
      ) : (
        <table className="ledger-table">
          <thead>
            <tr>
              <th>Destination</th>
              <th className="num">Clicks</th>
              <th className="num">Sessions</th>
            </tr>
          </thead>
          <tbody>
            {data.map((d) => (
              <tr key={d.dest}>
                <td className="ci-dest" title={d.dest}>{d.dest || 'Unknown'}</td>
                <td className="num">{d.total_clicks.toLocaleString()}</td>
                <td className="num">{d.unique_visitors.toLocaleString()}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </LedgerSection>
  );
};

// ---------------------------------------------------------------------------
// Variants
// ---------------------------------------------------------------------------

export const DEFAULT_VARIANT = '_default';

/** The rules of a route with conditional routing, or `null`. */
export function conditionalBranches(route: RouteDto): { key: string; dest?: string }[] | null {
  const policy = route.policy;
  if (!policy || typeof policy === 'string' || policy.type !== 'Conditional') return null;
  return policy.conditions.map((c, i) => ({ key: c.key, dest: c.dest ?? route.conditions?.[i]?.dest }));
}

/** A variant key named after the destination it serves now. */
export function variantLabel(key: string, route: RouteDto): { label: string; removed: boolean } {
  if (key === DEFAULT_VARIANT) return { label: `Default · ${route.dest || 'route destination'}`, removed: false };
  const branch = conditionalBranches(route)?.find((b) => b.key === key);
  if (!branch) return { label: `Removed branch (${key})`, removed: true };
  return { label: branch.dest || key, removed: false };
}

/** Variants of a route with conditional routing; nothing for other routes. */
export const RouteVariants: React.FC<{
  route: RouteDto;
  workspaceId: string;
  range: StatsRange;
  refreshKey?: number;
}> = ({ route, workspaceId, range, refreshKey }) => {
  const conditional = conditionalBranches(route) !== null;
  const routeId = route.id ?? null;
  const [conversionId, setConversionId] = useState<string | null>(null);

  const clicks = useLoad<VariantsStatsDto | null>(
    () => (conditional && routeId
      ? apiService.clickstream.getVariantsStats(workspaceId, scopeParams({ workspaceId, routeId }, range))
      : Promise.resolve(null)),
    [conditional, workspaceId, routeId, range, refreshKey]
  );

  // Conversions covering the route, each with its per-variant breakdown.
  const conversions = useLoad<{ item: ConversionSummaryItem; rows: BreakdownRow[] }[]>(async () => {
    if (!conditional || !routeId) return [];
    const days = { '24h': 1, '7d': 7, '30d': 30, '90d': 90 }[range] ?? 7;
    const period = periodDates(days);
    const items = await apiService.conversions.routeSummary(workspaceId, routeId, period);
    return Promise.all(
      items.map(async (item) => ({
        item,
        rows: await apiService.conversions.stats(workspaceId, item.conversion.id, 'variants', { ...period, route_id: routeId }),
      }))
    );
  }, [conditional, routeId, workspaceId, range, refreshKey]);

  if (!conditional) return null;

  const tracked = conversions.data ?? [];
  const selected = tracked.find((c) => c.item.conversion.id === conversionId) ?? tracked[0];
  const byKey = new Map((selected?.rows ?? []).map((r) => [r.key, r]));

  const data = clicks.data;
  const recorded = data ? data.variants.reduce((sum, v) => sum + v.total_clicks, 0) : 0;
  const rows = data
    ? [...data.variants].sort((a, b) => b.total_clicks - a.total_clicks).map((v) => ({
        ...v,
        ...variantLabel(v.variant, route),
        share: recorded > 0 ? v.total_clicks / recorded : 0,
        conversion: byKey.get(v.variant),
      }))
    : [];
  const since = data?.recorded_since && data.not_recorded > 0 ? data.recorded_since : null;

  return (
    <LedgerSection
      title="Variants"
      summary="Clicks per branch of this route's conditional routing"
      label="Variants"
      busy={clicks.loading && !!data}
    >
      {clicks.failed ? (
        <Unavailable what="Variants" />
      ) : !data ? (
        <div className="ci-loading">Loading…</div>
      ) : (
        <>
          {tracked.length > 1 && (
            <label className="ci-select">
              Conversion{' '}
              <select value={selected?.item.conversion.id} onChange={(e) => setConversionId(e.target.value)}>
                {tracked.map((c) => (
                  <option key={c.item.conversion.id} value={c.item.conversion.id}>{c.item.conversion.name}</option>
                ))}
              </select>
            </label>
          )}
          {rows.length === 0 ? (
            <Empty text="No clicks on its branches in this period" />
          ) : (
            <table className="ledger-table" aria-label="Variants">
              <thead>
                <tr>
                  <th>Branch</th>
                  <th className="num">Clicks</th>
                  <th className="num">Share</th>
                  {selected && <th className="num">Conversions</th>}
                  {selected && <th className="num">Rate</th>}
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => (
                  <tr key={r.variant} className={r.removed ? 'ci-removed' : undefined}>
                    <td className="ci-dest" title={r.label}>{r.label}</td>
                    <td className="num">{r.total_clicks.toLocaleString()}</td>
                    <td className="num">{Math.round(r.share * 100)}%</td>
                    {selected && <td className="num">{(r.conversion?.conversions ?? 0).toLocaleString()}</td>}
                    {selected && <td className="num">{formatRate(r.conversion?.rate ?? null)}</td>}
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          {(data.no_variant > 0 || data.not_recorded > 0) && (
            <p className="ci-footnote">
              {data.no_variant > 0 && `${data.no_variant.toLocaleString()} clicks were made while the route had no rules. `}
              {data.not_recorded > 0 &&
                `${data.not_recorded.toLocaleString()} clicks are not recorded${since ? `: variants are recorded since ${shortDate(since)}` : ''}.`}
            </p>
          )}
        </>
      )}
    </LedgerSection>
  );
};
