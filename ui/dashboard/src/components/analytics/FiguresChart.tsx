import React from 'react';
import {
  Area,
  AreaChart,
  Bar,
  BarChart,
  CartesianGrid,
  Line,
  LineChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';
import { DailyStatsDto } from '../../services/api';
import './FiguresChart.css';

/** The figures with a value per day, which the chart can show. */
export type Metric = 'clicks' | 'sessions' | 'visitors' | 'human' | 'bot';
export type ChartMode = 'area' | 'bar' | 'line';
export type DailyPoint = { date: string } & Record<Metric, number>;

const METRICS: Record<Metric, { series: string; title: string; note?: string }> = {
  clicks: { series: 'Clicks', title: 'Clicks Over Time' },
  sessions: { series: 'Sessions', title: 'Sessions Over Time' },
  visitors: {
    series: 'Visitors',
    title: 'Visitors Over Time',
    note: 'A visitor who comes back on another day counts on each of those days, so the days can add up to more than the Visitors figure.',
  },
  human: { series: 'Human clicks', title: 'Human Clicks Over Time' },
  bot: { series: 'Bot clicks', title: 'Bot Clicks Over Time' },
};

const MODES: { value: ChartMode; label: string }[] = [
  { value: 'area', label: 'Area' },
  { value: 'bar', label: 'Bar' },
  { value: 'line', label: 'Line' },
];

/** The API's daily figures as the chart's points. */
export const dailyPoints = (stats: DailyStatsDto[]): DailyPoint[] =>
  stats.map((s) => ({
    date: new Date(s.date).toLocaleDateString('en-US', { month: 'short', day: 'numeric' }),
    clicks: s.total_clicks,
    sessions: s.unique_clicks,
    visitors: s.unique_ips,
    human: s.human_clicks,
    bot: s.bot_clicks,
  }));

export const formatAxisNumber = (value: number): string => {
  if (value >= 1000000) return `${(value / 1000000).toFixed(1)}M`;
  if (value >= 1000) return `${Number((value / 1000).toFixed(1))}k`;
  return value.toString();
};

export const ChartTooltip = ({ active, payload, label }: any) => {
  if (!active || !payload?.length) return null;
  return (
    <div className="chart-tooltip">
      {label != null && label !== '' && <div className="chart-tooltip-label">{label}</div>}
      {payload.map((entry: any, i: number) => (
        <div key={i} className="chart-tooltip-row">
          <span className="chart-tooltip-dot" style={{ backgroundColor: entry.color || entry.fill }} />
          <span className="chart-tooltip-name">{entry.name}</span>
          <span className="chart-tooltip-value">
            {typeof entry.value === 'number' ? entry.value.toLocaleString() : entry.value}
          </span>
        </div>
      ))}
    </div>
  );
};

interface FigureProps {
  label: string;
  value: React.ReactNode;
  /** A change, a hint or a link under the value. */
  children?: React.ReactNode;
  /** What the figure counts, as a tooltip. */
  title?: string;
  testId?: string;
  /** Shares its line with another figure beside the chart. */
  half?: boolean;
  /** Gives the value the colour of clicks or revenue. */
  kind?: 'clicks' | 'revenue';
}

/** A key figure that only shows a value. */
export const Figure: React.FC<FigureProps> = ({ label, value, children, title, testId, half, kind }) => (
  <div className={`figure${half ? ' half' : ''}`} title={title}>
    <span className="figure-label">{label}</span>
    <span className={`figure-value${kind ? ` ${kind}` : ''}`} data-testid={testId}>{value}</span>
    {children}
  </div>
);

export interface MetricFigure extends FigureProps {
  metric: Metric;
}

interface FiguresChartProps {
  /** The figures the chart can show, as a row of tabs on it. */
  row: MetricFigure[];
  /** Plain figures at the end of the row. */
  rowExtra?: React.ReactNode;
  /** What belongs beside the chart. */
  side?: React.ReactNode;
  daily: DailyPoint[];
  /** What the chart covers, such as "for this route". */
  scope: string;
  metric: Metric;
  onMetricChange: (metric: Metric) => void;
  mode: ChartMode;
  onModeChange: (mode: ChartMode) => void;
}

/** Room for the last date. */
const margin = { top: 5, right: 20, bottom: 0, left: 0 };
const axis = { stroke: 'var(--text-muted)', fontSize: 11, tickLine: false, axisLine: false } as const;

/**
 * A page's key figures with the chart over time below them, and other figures
 * beside it when given. Selecting a figure that has daily values draws them in
 * the chart.
 */
const FiguresChart: React.FC<FiguresChartProps> = ({
  row,
  rowExtra,
  side,
  daily,
  scope,
  metric,
  onMetricChange,
  mode,
  onModeChange,
}) => {
  const { series, title, note } = METRICS[metric];
  const values = daily.map((p) => p[metric]);
  const total = values.reduce((sum, v) => sum + v, 0);

  const button = ({ metric: m, label, value, children, title: hint, testId }: MetricFigure) => {
    return (
      <button key={m} type="button" className="figure" title={hint} aria-pressed={m === metric} onClick={() => onMetricChange(m)}>
        <span className="figure-label">{label}</span>
        <span className="figure-value clicks" data-testid={testId}>{value}</span>
        {children}
      </button>
    );
  };

  const common = [
    <CartesianGrid key="grid" stroke="var(--border-primary)" vertical={false} />,
    <XAxis height={20} key="x" dataKey="date" {...axis} interval="preserveStartEnd" minTickGap={16} />,
    <YAxis key="y" {...axis} width={45} allowDecimals={false} tickFormatter={formatAxisNumber} />,
    <Tooltip key="tooltip" content={<ChartTooltip />} cursor={mode === 'bar' ? { fill: 'var(--accent-soft)' } : undefined} />,
  ];
  const activeDot = { r: 5, fill: 'var(--figure-clicks)', stroke: 'var(--bg-elevated)', strokeWidth: 2 };

  return (
    <section className={`figures-chart${side ? ' with-side' : ''}`} aria-label="Key figures">
      <div className="figures-chart-main">
        <div className="figures">
          <div className="figures-row">
            {row.map(button)}
            {rowExtra}
          </div>
        </div>
        <div className="figures-chart-head">
          <div className="ledger-head-text">
            <h3 className="ledger-title">{title}</h3>
            <p className="ledger-summary">Daily figures {scope}</p>
          </div>
          <div className="ledger-controls">
            {total > 0 && (
              <div className="chart-summary" role="group" aria-label="Chart summary">
                <span>Peak <strong>{Math.max(...values).toLocaleString()}</strong></span>
                <span>Avg <strong>{Math.round(total / values.length).toLocaleString()}/day</strong></span>
              </div>
            )}
            <div className="range-group" role="group" aria-label="Chart type">
              {MODES.map((m) => (
                <button
                  key={m.value}
                  type="button"
                  className={`range-btn ${mode === m.value ? 'active' : ''}`}
                  aria-pressed={mode === m.value}
                  onClick={() => onModeChange(m.value)}
                >
                  {m.label}
                </button>
              ))}
            </div>
          </div>
        </div>
        {note && <p className="figures-chart-note">{note}</p>}
        <div className="figures-chart-body">
          <ResponsiveContainer width="100%" height="100%">
            {mode === 'bar' ? (
              <BarChart data={daily} margin={margin}>
                {common}
                <Bar dataKey={metric} name={series} fill="var(--figure-clicks)" radius={[2, 2, 0, 0]} maxBarSize={42} animationDuration={300} />
              </BarChart>
            ) : mode === 'line' ? (
              <LineChart data={daily} margin={margin}>
                {common}
                <Line
                  type="monotone"
                  dataKey={metric}
                  name={series}
                  stroke="var(--figure-clicks)"
                  strokeWidth={2}
                  dot={{ r: 3, fill: 'var(--bg-elevated)', stroke: 'var(--figure-clicks)', strokeWidth: 2 }}
                  activeDot={activeDot}
                  animationDuration={300}
                />
              </LineChart>
            ) : (
              <AreaChart data={daily} margin={margin}>
                {common}
                <Area
                  type="monotone"
                  dataKey={metric}
                  name={series}
                  stroke="var(--figure-clicks)"
                  strokeWidth={2}
                  fill="var(--figure-clicks)"
                  fillOpacity={0.1}
                  dot={false}
                  activeDot={activeDot}
                  animationDuration={300}
                />
              </AreaChart>
            )}
          </ResponsiveContainer>
        </div>
      </div>
      {side && <div className="figures-side">{side}</div>}
    </section>
  );
};

export default FiguresChart;
