import React, { useEffect, useState } from 'react';
import {
  CalendarClock,
  Facebook,
  Ghost,
  Globe,
  Instagram,
  Linkedin,
  Link2,
  LucideIcon,
  MessageCircle,
  MessagesSquare,
  Monitor,
  Music2,
  Navigation,
  Pin,
  Share2,
  Split,
  Twitter,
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
import { browserIcon, UserAgentIcon } from '../UserAgentIcons';
import './ClickInsights.css';

/** The periods the Dashboard and route analytics offer. */
export type StatsRange = '24h' | '7d' | '30d' | '90d' | string;

/**
 * The UTC days of a range, counted like the pages' other click figures: from
 * the same time `range` ago until now.
 */
export function statsPeriod(range: StatsRange, now = new Date()): { fromDate: string; toDate: string } {
  const start = new Date(now.getTime());
  switch (range) {
    case '24h': start.setHours(start.getHours() - 24); break;
    case '30d': start.setDate(start.getDate() - 30); break;
    case '90d': start.setDate(start.getDate() - 90); break;
    default: start.setDate(start.getDate() - 7);
  }
  return { fromDate: start.toISOString().slice(0, 10), toDate: now.toISOString().slice(0, 10) };
}

/** Which clicks: a workspace's, or one route's. */
export interface StatsScope {
  workspaceId?: string | null;
  routeId?: string | null;
}

const scopeParams = (scope: StatsScope, range: StatsRange) => ({
  ...statsPeriod(range),
  workspaceId: scope.workspaceId ?? undefined,
  routeId: scope.routeId ?? undefined,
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

const Card: React.FC<{
  icon: LucideIcon;
  title: string;
  desc: string;
  label: string;
  busy?: boolean;
  children: React.ReactNode;
}> = ({ icon: Icon, title, desc, label, busy, children }) => (
  <section className="chart-card" aria-label={label}>
    <div className="chart-header">
      <h3 className="chart-title">
        <Icon size={16} />
        {title}
      </h3>
      <p className="chart-desc">{desc}</p>
    </div>
    <div className={`chart-body${busy ? ' content-refreshing' : ''}`} aria-busy={busy}>
      {children}
    </div>
  </section>
);

const Empty: React.FC<{ icon: LucideIcon; text: string }> = ({ icon: Icon, text }) => (
  <div className="empty-state">
    <div className="empty-state-icon">
      <Icon />
    </div>
    <p>{text}</p>
  </div>
);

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

export const ActivityHeatmap: React.FC<{ scope: StatsScope; range: StatsRange; refreshKey?: number }> = ({
  scope,
  range,
  refreshKey,
}) => {
  const { data, failed, loading } = useLoad(async () => {
    const tz = browserTimeZone();
    const params = scopeParams(scope, range);
    try {
      return { tz, cells: await apiService.clickstream.getActivityStats({ ...params, tz }) };
    } catch (err: any) {
      // A zone the server doesn't know: show UTC rather than nothing.
      if (err?.response?.status !== 400 || tz === 'UTC') throw err;
      return { tz: 'UTC', cells: await apiService.clickstream.getActivityStats({ ...params, tz: 'UTC' }) };
    }
  }, [scope.workspaceId, scope.routeId, range, refreshKey]);

  let body: React.ReactNode;
  if (failed) body = <Unavailable what="Activity" />;
  else if (!data) body = <div className="ci-loading">Loading…</div>;
  else {
    const { grid, max } = activityGrid(data.cells);
    body = max === 0 ? (
      <Empty icon={CalendarClock} text="No clicks in this period" />
    ) : (
      <>
        <div className="ci-heatmap" role="table" aria-label={`Clicks by weekday and hour, ${data.tz}`}>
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
                <span
                  key={hour}
                  role="cell"
                  className="ci-heatmap-cell"
                  data-clicks={clicks}
                  title={`${WEEKDAYS[day]} ${String(hour).padStart(2, '0')}:00 · ${clicks.toLocaleString()} clicks`}
                  style={clicks > 0 ? { opacity: 0.15 + 0.85 * (clicks / max) } : undefined}
                />
              ))}
            </div>
          ))}
        </div>
        <div className="ci-heatmap-legend" aria-hidden="true">
          <span>Less</span>
          <span className="ci-heatmap-swatch" />
          <span className="ci-heatmap-swatch filled" style={{ opacity: 0.25 }} />
          <span className="ci-heatmap-swatch filled" style={{ opacity: 0.5 }} />
          <span className="ci-heatmap-swatch filled" style={{ opacity: 0.75 }} />
          <span className="ci-heatmap-swatch filled" style={{ opacity: 1 }} />
          <span>More</span>
        </div>
      </>
    );
  }
  return (
    <Card
      icon={CalendarClock}
      title="Activity"
      desc={`Clicks by weekday and hour${data ? `, ${data.tz} time` : ''}`}
      label="Activity"
      busy={loading && !!data}
    >
      {body}
    </Card>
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
    () => apiService.clickstream.getSourcesStats({ ...scopeParams(scope, range), limit: 100 }),
    [scope.workspaceId, scope.routeId, range, refreshKey]
  );
  const [expanded, setExpanded] = useState(false);
  useEffect(() => setExpanded(false), [scope.workspaceId, scope.routeId, range]);

  const expandable = !!data && namedSourceCount(data) > SOURCES_COLLAPSED;
  const rows = data ? sourceRows(data, expanded ? SOURCES_EXPANDED : SOURCES_COLLAPSED) : [];
  const notRecorded = data?.not_recorded ?? 0;
  return (
    <Card
      icon={Share2}
      title="Traffic Sources"
      desc="Where clicks came from"
      label="Traffic sources"
      busy={loading && !!data}
    >
      {failed ? (
        <Unavailable what="Traffic sources" />
      ) : !data ? (
        <div className="ci-loading">Loading…</div>
      ) : rows.length === 0 && notRecorded === 0 ? (
        <Empty icon={Share2} text="No clicks in this period" />
      ) : (
        <>
          {rows.length > 0 && <BarList rows={rows} label="Traffic sources" />}
          {expandable && (
            <button type="button" className="ci-more" aria-expanded={expanded} onClick={() => setExpanded((e) => !e)}>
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
    </Card>
  );
};

// ---------------------------------------------------------------------------
// Devices and browsers
// ---------------------------------------------------------------------------

/** A breakdown the page has already loaded, as a card with a bar list, largest first. */
const BreakdownBars: React.FC<{
  icon: LucideIcon;
  title: string;
  desc: string;
  rows: BarRow[] | null;
  busy?: boolean;
}> = ({ icon, title, desc, rows, busy }) => {
  const sorted = rows ? [...rows].filter((r) => r.clicks > 0).sort((a, b) => b.clicks - a.clicks) : null;
  return (
    <Card icon={icon} title={title} desc={desc} label={title} busy={busy}>
      {!sorted ? (
        <div className="ci-loading">Loading…</div>
      ) : sorted.length === 0 ? (
        <Empty icon={icon} text="No clicks in this period" />
      ) : (
        <BarList rows={sorted} label={title} />
      )}
    </Card>
  );
};

/** Clicks per device, each row with its icon. `null` while loading. */
export const DeviceBars: React.FC<{
  devices: { label: string; clicks: number; icon: BarIcon }[] | null;
  desc?: string;
  busy?: boolean;
}> = ({ devices, desc = 'By device type', busy }) => (
  <BreakdownBars
    icon={Monitor}
    title="Devices"
    desc={desc}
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
    icon={Globe}
    title="Browsers"
    desc="By browser"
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
    () => apiService.clickstream.getTopDestinations({ ...scopeParams(scope, range), limit: 10 }),
    [scope.workspaceId, scope.routeId, range, refreshKey]
  );
  if (onlyIfSeveral && (failed || !data || data.length < 2)) return null;
  return (
    <Card
      icon={Navigation}
      title="Top Destinations"
      desc="Where clicks were sent"
      label="Top destinations"
      busy={loading && !!data}
    >
      {failed ? (
        <Unavailable what="Destinations" />
      ) : !data ? (
        <div className="ci-loading">Loading…</div>
      ) : data.length === 0 ? (
        <Empty icon={Navigation} text="No clicks in this period" />
      ) : (
        <table className="ci-table">
          <thead>
            <tr>
              <th>Destination</th>
              <th className="ci-num">Clicks</th>
              <th className="ci-num">Sessions</th>
            </tr>
          </thead>
          <tbody>
            {data.map((d) => (
              <tr key={d.dest}>
                <td className="ci-dest" title={d.dest}>{d.dest || 'Unknown'}</td>
                <td className="ci-num">{d.total_clicks.toLocaleString()}</td>
                <td className="ci-num">{d.unique_visitors.toLocaleString()}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Card>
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
  workspaceId?: string | null;
  range: StatsRange;
  refreshKey?: number;
}> = ({ route, workspaceId, range, refreshKey }) => {
  const conditional = conditionalBranches(route) !== null;
  const routeId = route.id ?? null;
  const [conversionId, setConversionId] = useState<string | null>(null);

  const clicks = useLoad<VariantsStatsDto | null>(
    () => (conditional && routeId
      ? apiService.clickstream.getVariantsStats(scopeParams({ routeId }, range))
      : Promise.resolve(null)),
    [conditional, routeId, range, refreshKey]
  );

  // Conversions covering the route, each with its per-variant breakdown.
  const conversions = useLoad<{ item: ConversionSummaryItem; rows: BreakdownRow[] }[]>(async () => {
    if (!conditional || !routeId || !workspaceId) return [];
    const days = { '24h': 1, '7d': 7, '30d': 30, '90d': 90 }[range] ?? 7;
    const period = periodDates(days);
    const items = await apiService.conversions.routeSummary(workspaceId, routeId, period);
    return Promise.all(
      items.map(async (item) => ({
        item,
        rows: await apiService.conversions.stats(workspaceId, item.conversion.id, 'variants', { ...period, routeId }),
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
    <Card
      icon={Split}
      title="Variants"
      desc="Clicks per branch of this route's conditional routing"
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
            <Empty icon={Split} text="No clicks on its branches in this period" />
          ) : (
            <table className="ci-table" aria-label="Variants">
              <thead>
                <tr>
                  <th>Branch</th>
                  <th className="ci-num">Clicks</th>
                  <th className="ci-num">Share</th>
                  {selected && <th className="ci-num">Conversions</th>}
                  {selected && <th className="ci-num">Rate</th>}
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => (
                  <tr key={r.variant} className={r.removed ? 'ci-removed' : undefined}>
                    <td className="ci-dest" title={r.label}>{r.label}</td>
                    <td className="ci-num">{r.total_clicks.toLocaleString()}</td>
                    <td className="ci-num">{Math.round(r.share * 100)}%</td>
                    {selected && <td className="ci-num">{(r.conversion?.conversions ?? 0).toLocaleString()}</td>}
                    {selected && <td className="ci-num">{formatRate(r.conversion?.rate ?? null)}</td>}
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
    </Card>
  );
};
