import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  Area,
  AreaChart,
  Bar,
  BarChart,
  CartesianGrid,
  LabelList,
  Line,
  LineChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';
import { ArrowDown, ArrowUp, SlidersHorizontal } from 'lucide-react';
import {
  apiService,
  BreakdownRow,
  ConversionDto,
  ConversionFunnel,
  ConversionStatsParams,
  ConversionSummary,
  ConversionTimeseries,
  RouteDto,
  TimeToConvertBucket,
} from '../../services/api';
import { getCountryDisplayName as countryName } from '../../utils/countries';
import Change from '../analytics/Change';
import { Figure } from '../analytics/FiguresChart';
import Dropdown from '../Dropdown';
import LedgerSection, { LoadError } from '../LedgerSection';
import RangeGroup from '../RangeGroup';
import LoadingSpinner from '../LoadingSpinner';
import RefreshButton from '../RefreshButton';
import WorldMap from '../WorldMap';
import {
  ChangeModifier,
  currencyFigures,
  formatChange,
  formatDuration,
  formatMoney,
  formatRate,
  periodDates,
  PERIODS,
  shortDate,
  SortKey,
  sortRows,
  UNKNOWN,
  displayKey,
} from './analyticsFormat';
import { errorMessage } from './validation';

const countryLabel = (key: string) => (key === UNKNOWN ? displayKey(key) : countryName(key));

interface Data {
  summary: ConversionSummary;
  timeseries: ConversionTimeseries;
  funnel: ConversionFunnel;
  timeToConvert: TimeToConvertBucket[];
  routes: BreakdownRow[];
  countries: BreakdownRow[];
  devices: BreakdownRow[];
  browsers: BreakdownRow[];
  sources: BreakdownRow[];
}

type Segment = Pick<ConversionStatsParams, 'route_id' | 'country' | 'device' | 'browser'>;
type Options = Record<keyof Segment, string[]>;

const SERIES = 'var(--figure-count)';
const AXIS = { stroke: 'var(--text-muted)', fontSize: 11, tickLine: false, axisLine: false } as const;

const Empty: React.FC<{ children?: React.ReactNode }> = ({ children }) => (
  <div className="ledger-empty">{children ?? 'No conversions in this period.'}</div>
);

/** A section of the page; the title also names it for screen readers. */
const Section: React.FC<{ title: string; summary?: React.ReactNode; children: React.ReactNode }> = (props) => (
  <LedgerSection {...props} label={props.title} />
);

const ChartTooltip = ({ active, payload, label, format }: any) => {
  if (!active || !payload?.length) return null;
  const rows = payload.filter((p: any) => p.value != null);
  if (!rows.length) return null;
  return (
    <div className="chart-tooltip">
      <div className="chart-tooltip-label">{label}</div>
      <div className="chart-tooltip-row">
        <span className="chart-tooltip-name">{rows[0].name}</span>
        <span className="chart-tooltip-value">{format(rows[0].value)}</span>
      </div>
      {rows[0].payload?.incomplete && <div className="chart-tooltip-label">Clicks can still convert</div>}
    </div>
  );
};

// ---------------------------------------------------------------------------

const Tile: React.FC<{ label: string; value: string; change?: { text: string; mod: ChangeModifier }; note?: string; revenue?: boolean }> = ({
  label,
  value,
  change,
  note,
  revenue,
}) => (
  <Figure label={label} value={value} kind={revenue ? 'revenue' : undefined}>
    {change && <Change {...change} />}
    {note && <span className="figure-note">{note}</span>}
  </Figure>
);

const KeyFigures: React.FC<{ summary: ConversionSummary; currency: string; days: number }> = ({ summary, currency, days }) => {
  const { current, previous } = summary;
  const cur = currencyFigures(current.currencies, currency);
  const prev = currencyFigures(previous.currencies, currency);
  const hadPrevious = previous.conversions > 0 || previous.clicks > 0;
  const change = (c: number | null | undefined, p: number | null | undefined) =>
    c == null ? undefined : formatChange(c, hadPrevious ? p ?? 0 : null, `${days}d`);
  const num = (v: string | null | undefined) => (v == null ? null : Number(v));
  return (
    <div className="figures">
      <div className="figures-lead">
        <Tile label="Conversions" value={current.conversions.toLocaleString()} change={change(current.conversions, previous.conversions)} />
        <Tile revenue label={`Net revenue (${currency})`} value={formatMoney(cur?.net_revenue ?? '0', currency)} change={change(num(cur?.net_revenue ?? '0'), num(prev?.net_revenue ?? '0'))} />
      </div>
      <div className="figures-row">
        <Tile
          label="Conversion rate"
          value={formatRate(current.rate)}
          change={change(current.rate, previous.rate)}
          note={current.rate == null ? 'No trackable clicks in this period' : `${current.converting_clicks.toLocaleString()} of ${current.clicks.toLocaleString()} clicks`}
        />
        <Tile revenue label="Average value" value={formatMoney(cur?.average_value, currency)} change={change(num(cur?.average_value), num(prev?.average_value))} />
        <Tile revenue label="Revenue per click" value={formatMoney(cur?.revenue_per_click, currency)} change={change(num(cur?.revenue_per_click), num(prev?.revenue_per_click))} />
      </div>
    </div>
  );
};

// ---------------------------------------------------------------------------

/** One trend with its own scale. */
const Plot: React.FC<{ title: string; summary: React.ReactNode; children: React.ReactNode }> = ({ title, summary, children }) => (
  <section className="cva-plot" aria-label={title}>
    <h4 className="field-label">{title}</h4>
    <p className="field-hint">{summary}</p>
    {children}
  </section>
);

const Trends: React.FC<{ series: ConversionTimeseries; currency: string }> = ({ series, currency }) => {
  const data = useMemo(() => {
    const days = series.days;
    return days.map((d, i) => {
      const pct = d.rate == null ? null : d.rate * 100;
      // The dotted line starts at the last complete day, so the two meet.
      const nextIncomplete = days[i + 1]?.incomplete;
      return {
        label: shortDate(d.date),
        incomplete: d.incomplete,
        conversions: d.conversions,
        revenue: Number(d.revenue[currency] ?? 0),
        rate: d.incomplete ? null : pct,
        rateIncomplete: d.incomplete || nextIncomplete ? pct : null,
      };
    });
  }, [series, currency]);
  const anyIncomplete = series.days.some((d) => d.incomplete);
  // A day whose neighbours have no value draws no line segment: mark it.
  const isolatedDot = (key: keyof typeof data[number]) => (props: { index?: number; cx?: number; cy?: number }) => {
    const i = props.index ?? 0;
    const has = (j: number) => data[j] != null && data[j][key] != null;
    if (!has(i) || has(i - 1) || has(i + 1) || props.cx == null || props.cy == null) return <g key={`${String(key)}-${i}`} />;
    return <circle key={`${String(key)}-${i}`} cx={props.cx} cy={props.cy} r={4} fill={SERIES} stroke="var(--bg-secondary)" strokeWidth={2} />;
  };
  const xAxis = <XAxis dataKey="label" {...AXIS} interval="preserveStartEnd" minTickGap={16} />;
  const grid = <CartesianGrid strokeDasharray="3 3" stroke="var(--border-secondary)" vertical={false} />;

  return (
    <LedgerSection
      title="Trends"
      summary={`${data[0]?.label ?? ''} – ${data[data.length - 1]?.label ?? ''}`}
    >
    <div className="cva-trends">
      <Plot title="Conversions" summary="Final-step events, by the day they happened">
        <div className="cva-chart">
          <ResponsiveContainer width="100%" height="100%">
            <LineChart data={data} margin={{ top: 5, right: 18 }} syncId="cva-trends">
              {grid}
              {xAxis}
              <YAxis {...AXIS} width={40} allowDecimals={false} />
              <Tooltip content={<ChartTooltip format={(v: number) => v.toLocaleString()} />} />
              <Line type="monotone" dataKey="conversions" name="Conversions" stroke={SERIES} strokeWidth={2} dot={false} isAnimationActive={false} />
            </LineChart>
          </ResponsiveContainer>
        </div>
      </Plot>
      <Plot
        title="Conversion rate"
        summary={
          anyIncomplete
            ? `By the day of the click. Dotted from ${shortDate(series.incomplete_from)}: those clicks can still convert.`
            : 'By the day of the click'
        }
      >
        <div className="cva-chart">
          <ResponsiveContainer width="100%" height="100%">
            <LineChart data={data} margin={{ top: 5, right: 18 }} syncId="cva-trends">
              {grid}
              {xAxis}
              <YAxis {...AXIS} width={40} tickFormatter={(v) => `${v}%`} />
              <Tooltip content={<ChartTooltip format={(v: number) => `${v.toFixed(1)}%`} />} />
              <Line type="monotone" dataKey="rate" name="Rate" stroke={SERIES} strokeWidth={2} dot={isolatedDot('rate')} isAnimationActive={false} />
              <Line type="monotone" dataKey="rateIncomplete" name="Rate (incomplete)" stroke={SERIES} strokeWidth={2} strokeDasharray="4 4" dot={isolatedDot('rateIncomplete')} isAnimationActive={false} legendType="none" />
            </LineChart>
          </ResponsiveContainer>
        </div>
      </Plot>
      <Plot title={`Net revenue (${currency})`} summary="By the day of the conversion; refunds count on that day">
        <div className="cva-chart">
          <ResponsiveContainer width="100%" height="100%">
            <AreaChart data={data} margin={{ top: 5, right: 18 }} syncId="cva-trends">
              {grid}
              {xAxis}
              <YAxis {...AXIS} width={56} />
              <Tooltip content={<ChartTooltip format={(v: number) => formatMoney(String(v), currency)} />} />
              <Area type="monotone" dataKey="revenue" name="Net revenue" stroke="var(--figure-revenue-line)" fill="var(--figure-revenue)" fillOpacity={0.18} strokeWidth={2} dot={false} isAnimationActive={false} />
            </AreaChart>
          </ResponsiveContainer>
        </div>
      </Plot>
    </div>
    </LedgerSection>
  );
};

// ---------------------------------------------------------------------------

export const Funnel: React.FC<{ funnel: ConversionFunnel; stepNames: Record<string, string> }> = ({ funnel, stepNames }) => {
  const top = funnel.stages[0]?.clicks ?? 0;
  if (top === 0) return <Empty>No trackable clicks in this period.</Empty>;
  return (
    <ol className="cva-funnel">
      {funnel.stages.map((s, i) => {
        const name = i === 0 ? 'Trackable clicks' : stepNames[s.step] ?? s.step;
        const inferred = s.clicks - s.observed;
        const detail =
          i === 0
            ? `${s.clicks.toLocaleString()} clicks`
            : `${s.clicks.toLocaleString()} clicks: ${s.observed.toLocaleString()} observed, ${inferred.toLocaleString()} inferred`;
        return (
          <li key={s.step || 'clicks'} className="cva-funnel-row" title={detail} tabIndex={0} aria-label={`${name}: ${detail}`}>
            <span className="cva-funnel-name">{name}</span>
            <span className="cva-funnel-track">
              <span className={`cva-funnel-bar${i === 0 ? ' of-clicks' : ''}`} style={{ width: `${(s.clicks / top) * 100}%` }} />
            </span>
            <span className="cva-funnel-value">
              {s.clicks.toLocaleString()}
              {s.completion != null && <span className="cva-muted"> · {formatRate(s.completion)}</span>}
            </span>
            <span className="cva-funnel-meta">
              {i > 0 && (s.median_ms != null ? `median ${formatDuration(s.median_ms)}` : 'median –')}
              {inferred > 0 && <span className="cva-muted"> · {inferred.toLocaleString()} inferred</span>}
            </span>
            <span className="cva-funnel-tip" role="tooltip">
              {i === 0 ? detail : (
                <>
                  Observed {s.observed.toLocaleString()} · Inferred {inferred.toLocaleString()}
                  {s.timed_clicks > 0 && <> · timed over {s.timed_clicks.toLocaleString()}</>}
                </>
              )}
            </span>
          </li>
        );
      })}
    </ol>
  );
};

// ---------------------------------------------------------------------------

/** Horizontal bars, largest first, each with its value as text. */
export const RankedBars: React.FC<{ rows: BreakdownRow[]; label?: (key: string) => string; limit?: number }> = ({
  rows,
  label = displayKey,
  limit = 8,
}) => {
  const shown = rows.filter((r) => r.conversions > 0).slice(0, limit);
  if (!shown.length) return <Empty />;
  const max = Math.max(...shown.map((r) => r.conversions));
  return (
    <ol className="cva-ranked">
      {shown.map((r) => (
        <li key={r.key} className="cva-ranked-row">
          <span className="cva-ranked-name">{label(r.key) || 'Unknown'}</span>
          <span className="cva-funnel-track">
            <span className="cva-funnel-bar" style={{ width: `${(r.conversions / max) * 100}%` }} />
          </span>
          <span className="cva-funnel-value">
            {r.conversions.toLocaleString()}
            {r.rate != null && <span className="cva-muted"> · {formatRate(r.rate)}</span>}
          </span>
        </li>
      ))}
    </ol>
  );
};

const SOURCE_COLORS: Record<string, string> = { browser: 'var(--figure-count)', server: 'var(--figure-count-2)' };

export const Sources: React.FC<{ rows: BreakdownRow[] }> = ({ rows }) => {
  const total = rows.reduce((n, r) => n + r.conversions, 0);
  if (!total) return <Empty />;
  const order = ['browser', 'server'];
  const shown = order.map((key) => rows.find((r) => r.key === key) ?? { key, conversions: 0 });
  return (
    <div>
      <div className="cva-stack" role="img" aria-label={shown.map((r) => `${r.key} ${r.conversions}`).join(', ')}>
        {shown
          .filter((r) => r.conversions > 0)
          .map((r) => (
            <span key={r.key} style={{ flexGrow: r.conversions, background: SOURCE_COLORS[r.key] }} />
          ))}
      </div>
      <ul className="cva-legend">
        {shown.map((r) => (
          <li key={r.key}>
            <span className="cva-legend-dot" style={{ background: SOURCE_COLORS[r.key] }} />
            {r.key === 'browser' ? 'Browser' : 'Server'} {r.conversions.toLocaleString()}{' '}
            <span className="cva-muted">({formatRate(r.conversions / total)})</span>
          </li>
        ))}
      </ul>
    </div>
  );
};

const COLUMNS: { key: SortKey; label: string }[] = [
  { key: 'key', label: 'Route' },
  { key: 'clicks', label: 'Clicks' },
  { key: 'conversions', label: 'Conversions' },
  { key: 'rate', label: 'Rate' },
  { key: 'revenue', label: 'Revenue' },
];

export const RoutesTable: React.FC<{ rows: BreakdownRow[]; currency: string; routeName: (id: string) => string }> = ({
  rows,
  currency,
  routeName,
}) => {
  const [sort, setSort] = useState<{ key: SortKey; desc: boolean }>({ key: 'conversions', desc: true });
  const sorted = useMemo(() => {
    const named = rows.map((r) => ({ ...r, key: routeName(r.key) }));
    return sortRows(named, sort.key, currency, sort.desc);
  }, [rows, sort, currency, routeName]);
  if (!rows.some((r) => r.conversions > 0 || (r.clicks ?? 0) > 0)) return <Empty />;
  const heading = (c: typeof COLUMNS[number]) => (c.key === 'revenue' ? `Revenue (${currency})` : c.label);
  const max = Math.max(1, ...rows.map((r) => r.conversions));
  return (
    <>
      <div className="cva-sort">
        <span className="field-label">Sort by</span>
        <Dropdown
          label="Sort by"
          value={sort.key}
          onChange={(key) => setSort({ key: key as SortKey, desc: key !== 'key' })}
          options={COLUMNS.map((c) => ({ value: c.key, label: heading(c) }))}
        />
      </div>
      <table className="ledger-table cva-table" role="table">
        <thead>
          <tr role="row">
            {COLUMNS.map((c) => {
              const active = sort.key === c.key;
              const Arrow = active && !sort.desc ? ArrowUp : ArrowDown;
              return (
                <th
                  key={c.key}
                  role="columnheader"
                  aria-sort={active ? (sort.desc ? 'descending' : 'ascending') : 'none'}
                  className={c.key === 'key' ? '' : 'num'}
                >
                  <button
                    type="button"
                    className={`sort-btn${active ? ' active' : ''}`}
                    onClick={() => setSort((s) => ({ key: c.key, desc: s.key === c.key ? !s.desc : c.key !== 'key' }))}
                  >
                    {heading(c)}
                    <Arrow size={12} aria-hidden />
                  </button>
                </th>
              );
            })}
          </tr>
        </thead>
        <tbody>
          {sorted.map((r) => (
            <tr key={r.key} role="row">
              <td role="cell" className="cva-route-name">{r.key}</td>
              <td role="cell" className="num cva-more clicks" data-label="clicks">{(r.clicks ?? 0).toLocaleString()}</td>
              <td role="cell" className="num cva-main">
                <span className="cva-inline-bar" style={{ width: `${(r.conversions / max) * 3}rem` }} aria-hidden />
                {r.conversions.toLocaleString()}
              </td>
              <td role="cell" className="num cva-more" data-label="rate">{formatRate(r.rate)}</td>
              <td role="cell" className={`num cva-more${r.revenue[currency] != null ? ' revenue' : ''}`}>{r.revenue[currency] != null ? formatMoney(r.revenue[currency], currency) : '–'}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
};

const TimeToConvert: React.FC<{ buckets: TimeToConvertBucket[] }> = ({ buckets }) => {
  if (!buckets.some((b) => b.clicks > 0)) return <Empty />;
  return (
    <div className="cva-chart">
      <ResponsiveContainer width="100%" height="100%">
        <BarChart data={buckets} margin={{ top: 20 }}>
          <CartesianGrid strokeDasharray="3 3" stroke="var(--border-secondary)" vertical={false} />
          <XAxis dataKey="bucket" {...AXIS} />
          <YAxis {...AXIS} width={40} allowDecimals={false} />
          <Tooltip content={<ChartTooltip format={(v: number) => `${v.toLocaleString()} clicks`} />} cursor={{ fill: 'var(--bg-tertiary)' }} />
          <Bar dataKey="clicks" name="Converting clicks" fill={SERIES} radius={[1, 1, 0, 0]} isAnimationActive={false}>
            <LabelList dataKey="clicks" position="top" fill="var(--text-secondary)" fontSize={11} />
          </Bar>
        </BarChart>
      </ResponsiveContainer>
    </div>
  );
};

// ---------------------------------------------------------------------------

const FILTERS: { key: keyof Segment; label: string; all: string }[] = [
  { key: 'route_id', label: 'Route', all: 'All routes' },
  { key: 'country', label: 'Country', all: 'All countries' },
  { key: 'device', label: 'Device', all: 'All devices' },
  { key: 'browser', label: 'Browser', all: 'All browsers' },
];

// The route list takes at most 100 IDs a request.
const ROUTE_PAGE = 100;
const ROUTE_SEARCH_PAGE = 20;
const ROUTE_SEARCH_DEBOUNCE_MS = 250;

// Dropdown menus are portalled to <body>, so they are outside the panel in the DOM.
const DROPDOWN_MENU = '.app-select-menu';

const keys = (rows: BreakdownRow[]) => rows.map((r) => r.key).filter(Boolean);

const ConversionAnalytics: React.FC<{ conversion: ConversionDto }> = ({ conversion }) => {
  const [days, setDays] = useState(30);
  const [segment, setSegment] = useState<Segment>({});
  const [currency, setCurrency] = useState(conversion.currency);
  const [data, setData] = useState<Data | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  // Bumped by the refresh button to fetch the same period again.
  const [reload, setReload] = useState(0);
  const [filtersOpen, setFiltersOpen] = useState(false);
  const filtersRef = useRef<HTMLDivElement>(null);
  const filtersToggleRef = useRef<HTMLButtonElement>(null);
  const filtersPanelRef = useRef<HTMLDivElement>(null);
  const [options, setOptions] = useState<Options>({ route_id: [], country: [], device: [], browser: [] });
  const [routeNames, setRouteNames] = useState<Record<string, string>>({});

  const draft = conversion.status === 'Draft';
  const segmented = Object.values(segment).some(Boolean);

  useEffect(() => {
    if (draft) return;
    let current = true;
    const params: ConversionStatsParams = { ...periodDates(days), ...segment };
    const get = <K extends Parameters<typeof apiService.conversions.stats>[2]>(kind: K) =>
      apiService.conversions.stats(conversion.workspace_id, conversion.id, kind, params);
    setLoading(true);
    Promise.all([
      get('summary'), get('timeseries'), get('funnel'), get('time-to-convert'),
      get('routes'), get('geographic'), get('devices'), get('browsers'), get('sources'),
    ])
      .then(([summary, timeseries, funnel, timeToConvert, routes, countries, devices, browsers, sources]) => {
        if (!current) return;
        setData({ summary, timeseries, funnel, timeToConvert, routes, countries, devices, browsers, sources });
        setError(null);
        // Filter choices come from unfiltered results, so they don't shrink
        // to the selected value.
        if (!Object.values(segment).some(Boolean)) {
          setOptions({ route_id: keys(routes), country: keys(countries), device: keys(devices), browser: keys(browsers) });
        }
      })
      .catch((err) => current && setError(errorMessage(err, 'Failed to load analytics.')))
      .finally(() => current && setLoading(false));
    return () => {
      current = false;
    };
  }, [conversion.workspace_id, conversion.id, days, segment, draft, reload]);

  // Route names are looked up for the routes on show, a page of IDs at a time,
  // so workspaces with many routes still get names rather than IDs.
  const requestedNames = useRef(new Set<string>());
  const addNames = useCallback(
    (routes: RouteDto[]) =>
      setRouteNames((names) => ({ ...names, ...Object.fromEntries(routes.filter((r) => r.id).map((r) => [r.id!, r.link])) })),
    []
  );
  useEffect(() => {
    if (!data) return;
    const wanted = [...data.routes.map((r) => r.key), ...options.route_id, ...(segment.route_id ? [segment.route_id] : [])];
    const missing = Array.from(new Set(wanted)).filter((id) => id !== UNKNOWN && !requestedNames.current.has(id));
    if (!missing.length) return;
    missing.forEach((id) => requestedNames.current.add(id));
    for (let i = 0; i < missing.length; i += ROUTE_PAGE) {
      const ids = missing.slice(i, i + ROUTE_PAGE);
      apiService.routes
        .list(conversion.workspace_id, { ids, page_size: ROUTE_PAGE })
        .then((page) => addNames(page.data))
        .catch(() => ids.forEach((id) => requestedNames.current.delete(id)));
    }
  }, [data, options.route_id, segment.route_id, conversion.workspace_id, addNames]);

  // The Route filter searches the workspace's routes on the server.
  const [routeQuery, setRouteQuery] = useState('');
  const [routeResults, setRouteResults] = useState<string[] | null>(null);
  const [routeSearching, setRouteSearching] = useState(false);
  useEffect(() => {
    const q = routeQuery.trim();
    if (!q) {
      setRouteResults(null);
      setRouteSearching(false);
      return;
    }
    let current = true;
    setRouteSearching(true);
    const scope = conversion.route_ids;
    const timer = setTimeout(() => {
      apiService.routes
        .list(conversion.workspace_id, {
          search: q,
          page_size: ROUTE_SEARCH_PAGE,
          ids: scope && scope.length <= ROUTE_PAGE ? scope : undefined,
        })
        .then((page) => {
          if (!current) return;
          const found = page.data.filter((r) => r.id && (!scope || scope.includes(r.id)));
          addNames(found);
          setRouteResults(found.map((r) => r.id!));
        })
        .catch(() => current && setRouteResults([]))
        .finally(() => current && setRouteSearching(false));
    }, ROUTE_SEARCH_DEBOUNCE_MS);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [routeQuery, conversion.workspace_id, conversion.route_ids, addNames]);

  useEffect(() => {
    if (!filtersOpen) return;
    filtersPanelRef.current?.querySelector<HTMLElement>('button')?.focus();
    const onMouseDown = (e: MouseEvent) => {
      const target = e.target as Element;
      if (filtersRef.current?.contains(target) || target.closest?.(DROPDOWN_MENU)) return;
      setFiltersOpen(false);
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      // An open dropdown takes this Escape to close itself.
      if (document.querySelector(DROPDOWN_MENU)) return;
      setFiltersOpen(false);
      filtersToggleRef.current?.focus();
    };
    document.addEventListener('mousedown', onMouseDown);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('mousedown', onMouseDown);
      document.removeEventListener('keydown', onKeyDown);
    };
  }, [filtersOpen]);

  const routeName = useMemo(() => (id: string) => routeNames[id] ?? id, [routeNames]);
  const stepNames = useMemo(
    () => Object.fromEntries([...conversion.steps, ...conversion.archived_steps].map((s) => [s.key, s.name])),
    [conversion]
  );

  if (draft) {
    return (
      <Empty>Analytics start once the conversion is activated.</Empty>
    );
  }
  if (!data) {
    return error ? <LoadError title="Error Loading Analytics" message={error} onRetry={() => setReload((n) => n + 1)} /> : <LoadingSpinner message="Loading analytics..." />;
  }

  const { summary } = data;
  const currencies = Array.from(
    new Set([conversion.currency, ...summary.current.currencies.map((c) => c.currency), ...summary.previous.currencies.map((c) => c.currency)])
  ).sort();
  const label = (key: keyof Segment, v: string) =>
    key === 'route_id' ? routeName(v) : key === 'country' ? countryLabel(v) : displayKey(v);
  const totalCountry = data.countries.reduce((n, r) => n + r.conversions, 0);

  return (
    <div className="cva">
      <div className="toolbar cva-toolbar">
        <RangeGroup options={PERIODS.map((p) => ({ value: p.days, label: p.label }))} value={days} onChange={setDays} />
        <RefreshButton onClick={() => setReload((n) => n + 1)} loading={loading} label="Refresh analytics" />
        {currencies.length > 1 && (
          <label className="cva-field">
            <span>Currency</span>
            <Dropdown value={currency} onChange={setCurrency} options={currencies.map((c) => ({ value: c, label: c }))} />
          </label>
        )}
        <div className="cva-filters-anchor" ref={filtersRef}>
          <button
            ref={filtersToggleRef}
            type="button"
            className="btn btn-outline"
            aria-expanded={filtersOpen}
            aria-controls="cva-filters"
            onClick={() => setFiltersOpen((o) => !o)}
          >
            <SlidersHorizontal size={14} aria-hidden /> Filters{segmented ? ` (${Object.values(segment).filter(Boolean).length})` : ''}
          </button>
          <div id="cva-filters" ref={filtersPanelRef} className="cva-filters" role="dialog" aria-label="Filters" hidden={!filtersOpen}>
            {FILTERS.map((f) => {
              const values = Array.from(new Set([...options[f.key], ...(segment[f.key] ? [segment[f.key]!] : [])]));
              const remote = f.key === 'route_id';
              const choices =
                remote && routeResults
                  ? routeResults.map((v) => ({ value: v, label: label(f.key, v) }))
                  : [{ value: '', label: f.all }, ...values.map((v) => ({ value: v, label: label(f.key, v) }))];
              return (
                <label key={f.key} className="cva-field">
                  <span>{f.label}</span>
                  <Dropdown
                    block
                    align="right"
                    searchable
                    searchPlaceholder={`Search ${f.all.slice(4)}`}
                    onSearch={remote ? setRouteQuery : undefined}
                    searching={remote && routeSearching}
                    value={segment[f.key] ?? ''}
                    onChange={(v) => setSegment((s) => ({ ...s, [f.key]: v || undefined }))}
                    options={choices}
                  />
                </label>
              );
            })}
            {segmented && (
              <button type="button" className="btn btn-outline cva-filters-clear" onClick={() => setSegment({})}>Clear</button>
            )}
          </div>
        </div>
      </div>

      <div className={loading ? 'content-refreshing' : undefined} aria-busy={loading}>
      {error && <div className="alert alert-error">{error}</div>}
      {conversion.route_ids && conversion.route_ids.length > 0 && (
        <p className="cva-note">Figures cover this conversion's current routes for the whole period.</p>
      )}

      <KeyFigures summary={summary} currency={currency} days={days} />
      {summary.current.unattributed != null && summary.current.unattributed > 0 && (
        <p className="cva-note">
          {summary.current.unattributed.toLocaleString()} unattributed{' '}
          {summary.current.unattributed === 1 ? 'event' : 'events'}: counted in conversions and revenue, not in the rate, funnel or breakdowns.
        </p>
      )}

      <Trends series={data.timeseries} currency={currency} />

      <Section title="Funnel" summary="Clicks of the period reaching each step; the time is from the stage before">
        <Funnel funnel={data.funnel} stepNames={stepNames} />
      </Section>

      <div className="ledger-pair">
        <Section title="Time to convert" summary="From click to conversion, per converting click">
          <TimeToConvert buckets={data.timeToConvert} />
        </Section>
        <Section title="Source" summary="Where conversions were reported from">
          <Sources rows={data.sources} />
        </Section>
      </div>

      <Section title="Routes" summary="By the day of the click">
        <RoutesTable rows={data.routes} currency={currency} routeName={routeName} />
      </Section>

      <div className="cva-grid">
        <Section title="Countries" summary="Conversions by the click's country">
          {totalCountry > 0 && (
            <WorldMap
              valueLabel="Conversions"
              height={260}
              data={data.countries.filter((r) => r.conversions > 0 && r.key !== UNKNOWN).map((r) => ({
                name: r.key,
                clicks: r.conversions,
                percentage: (r.conversions / totalCountry) * 100,
              }))}
            />
          )}
          <RankedBars rows={data.countries} label={countryLabel} limit={5} />
        </Section>
        <Section title="Devices">
          <RankedBars rows={data.devices} />
        </Section>
        <Section title="Browsers">
          <RankedBars rows={data.browsers} />
        </Section>
      </div>
      </div>
    </div>
  );
};

export default ConversionAnalytics;
