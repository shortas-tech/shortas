import React, { useState, useEffect, useCallback, useMemo } from 'react';
import { Link } from 'react-router-dom';
import {
  AreaChart,
  Area,
  BarChart,
  Bar,
  LineChart,
  Line,
  XAxis,
  YAxis,
  Tooltip,
  ResponsiveContainer,
  CartesianGrid
} from 'recharts';
import {
  Users,
  MousePointerClick,
  Globe,
  Activity,
  Bot,
  Target,
  RefreshCw,
  BarChart3,
  TrendingUp,
  AlertTriangle,
  Ban,
  ShieldAlert,
  ArrowUp,
  ArrowDown,
  ArrowUpDown,
  ExternalLink,
  Layers,
} from 'lucide-react';
import {
  apiService,
  ClickAnalytics,
  RoutePerformanceDto,
  BlockedRouteSummaryDto,
  DomainSummaryDto,
  SummaryStatsDto,
} from '../services/api';
import { clicksByBrowser, clicksByCountry, clicksByDeviceType } from '../utils/clickStats';
import { getCountryTopologyKey } from '../utils/countries';
import { deviceTypeIcon } from './UserAgentIcons';
import { useWorkspace } from '../contexts/WorkspaceContext';
import LoadingSpinner from './LoadingSpinner';
import RefreshButton from './RefreshButton';
import WorldMap from './WorldMap';
import ConversionsTile from './conversions/ConversionsTile';
import { ConversionsOffer, WorkspaceConversionStats } from './conversions/ConversionStats';
import { useWorkspaceConversions } from './conversions/useConversions';
import { ActivityHeatmap, BrowserBars, DeviceBars, TopDestinations, TrafficSources } from './analytics/ClickInsights';
import { useAnalyticsPaused } from '../hooks/useAnalyticsPaused';
import { AnalyticsPausedPanel } from './plans/PlanHints';
import './DesignSystem.css';

// Dashboard-specific widgets not covered by the shared DesignSystem.css
// primitives (tooltip, pie legend, bar list, attention list).
const dashboardStyles = `
.db-tooltip {
  background: var(--bg-elevated);
  border: 1px solid var(--border-primary);
  border-radius: var(--radius-lg);
  padding: 0.625rem 0.875rem;
  box-shadow: var(--shadow-lg);
  font-variant-numeric: tabular-nums;
}

.db-tooltip-label {
  font-size: 0.72rem;
  font-weight: 600;
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.03em;
  margin-bottom: 0.375rem;
  padding-bottom: 0.375rem;
  border-bottom: 1px solid var(--border-primary);
}

.db-tooltip-row {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.2rem 0;
  font-size: 0.8125rem;
}

.db-tooltip-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  flex-shrink: 0;
}

.db-tooltip-name {
  color: var(--text-secondary);
  flex: 1;
}

.db-tooltip-value {
  font-weight: 700;
  color: var(--text-primary);
}

.db-chart-controls {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  flex-wrap: wrap;
}

.db-chart-summary {
  display: inline-flex;
  align-items: center;
  gap: 0.5rem;
  flex-wrap: wrap;
}

.db-metric-chip {
  display: inline-flex;
  align-items: center;
  gap: 0.3rem;
  padding: 0.25rem 0.625rem;
  border-radius: 999px;
  background: var(--bg-tertiary);
  color: var(--text-secondary);
  font-size: 0.72rem;
  font-variant-numeric: tabular-nums;
}

.db-metric-chip strong {
  color: var(--text-primary);
  font-weight: 700;
}

.db-mode-toggle {
  display: inline-flex;
  padding: 2px;
  background: var(--bg-tertiary);
  border: 1px solid var(--border-primary);
  border-radius: var(--radius-lg);
  gap: 2px;
}

.db-mode-btn {
  display: inline-flex;
  align-items: center;
  gap: 0.3rem;
  padding: 0.28rem 0.625rem;
  border: none;
  border-radius: var(--radius-md);
  background: transparent;
  color: var(--text-secondary);
  font-size: 0.72rem;
  font-weight: 600;
  cursor: pointer;
  transition: background var(--transition-fast), color var(--transition-fast), box-shadow var(--transition-fast);
}

.db-mode-btn:hover:not(.active) {
  color: var(--text-primary);
}

.db-mode-btn.active {
  background: var(--bg-elevated);
  color: var(--color-primary);
  box-shadow: var(--shadow-sm);
}

.db-sort-btn {
  display: inline-flex;
  align-items: center;
  gap: 0.3rem;
  border: none;
  background: transparent;
  padding: 0;
  color: inherit;
  font: inherit;
  font-weight: inherit;
  text-transform: inherit;
  letter-spacing: inherit;
  cursor: pointer;
  transition: color var(--transition-fast);
}

.db-sort-btn:hover,
.db-sort-btn.active {
  color: var(--color-primary);
}

.db-route-link {
  display: inline-flex;
  align-items: center;
  gap: 0.35rem;
  color: var(--text-primary);
  text-decoration: none;
  font-weight: 600;
  transition: color var(--transition-fast);
}

.db-route-link:hover {
  color: var(--color-primary);
}

.db-route-link svg {
  opacity: 0;
  transition: opacity var(--transition-fast), transform var(--transition-fast);
}

.unified-table tbody tr:hover .db-route-link svg,
.db-route-link:focus-visible svg {
  opacity: 0.75;
  transform: translate(1px, -1px);
}

.db-clicks-cell {
  min-width: 110px;
}

.db-clicks-bar {
  margin-top: 0.25rem;
  height: 4px;
  background: var(--bg-tertiary);
  border-radius: 999px;
  overflow: hidden;
  max-width: 110px;
}

.db-clicks-bar-fill {
  height: 100%;
  background: var(--color-primary);
  border-radius: 999px;
  transition: width 0.3s ease;
}

.db-rank-pill {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border-radius: 50%;
  background: var(--bg-tertiary);
  color: var(--text-muted);
  font-size: 0.6875rem;
  font-weight: 700;
  flex-shrink: 0;
  font-variant-numeric: tabular-nums;
}

.db-rank-pill.top-1 {
  background: rgba(245, 158, 11, 0.16);
  color: #b45309;
}

.db-rank-pill.top-2 {
  background: rgba(148, 163, 184, 0.2);
  color: var(--text-secondary);
}

.db-rank-pill.top-3 {
  background: rgba(59, 130, 246, 0.14);
  color: var(--primary-600);
}

[data-theme="dark"] .db-rank-pill.top-1 { color: #fbbf24; }
[data-theme="dark"] .db-rank-pill.top-3 { color: var(--primary-400); }

.db-country-list {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.db-country-row {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.45rem 0.5rem;
  margin: 0 -0.5rem;
  border-radius: var(--radius-lg);
  cursor: default;
  transition: background var(--transition-fast), transform var(--transition-fast);
}

.db-country-row:hover,
.db-country-row.highlighted {
  background: var(--bg-tertiary);
}

.db-country-rank {
  width: 22px;
  height: 22px;
  border-radius: 50%;
  background: var(--bg-tertiary);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 0.6875rem;
  font-weight: 700;
  color: var(--text-muted);
  flex-shrink: 0;
  font-variant-numeric: tabular-nums;
}

.db-country-rank.top-1 {
  background: rgba(245, 158, 11, 0.16);
  color: #b45309;
}

.db-country-rank.top-2 {
  background: rgba(148, 163, 184, 0.22);
  color: var(--text-secondary);
}

.db-country-rank.top-3 {
  background: rgba(59, 130, 246, 0.14);
  color: var(--primary-600);
}

[data-theme="dark"] .db-country-rank.top-1 { color: #fbbf24; }
[data-theme="dark"] .db-country-rank.top-3 { color: var(--primary-400); }

.db-country-name {
  flex: 1;
  font-size: 0.8125rem;
  font-weight: 500;
  color: var(--text-primary);
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.db-country-bar-wrap {
  flex: 1;
  max-width: 140px;
}

.db-country-bar {
  height: 7px;
  background: var(--bg-tertiary);
  border-radius: 999px;
  overflow: hidden;
}

.db-country-row:hover .db-country-bar,
.db-country-row.highlighted .db-country-bar {
  background: var(--border-primary);
}

.db-country-bar-fill {
  height: 100%;
  background: linear-gradient(90deg, var(--primary-500), var(--primary-400));
  border-radius: 999px;
  transition: width 0.35s cubic-bezier(0.16, 1, 0.3, 1);
}

.db-country-value {
  font-size: 0.8125rem;
  font-weight: 600;
  color: var(--text-primary);
  min-width: 50px;
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.db-country-pct {
  font-size: 0.75rem;
  color: var(--text-muted);
  min-width: 38px;
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.db-map-legend {
  display: inline-flex;
  align-items: center;
  gap: 0.375rem;
  font-size: 0.72rem;
  color: var(--text-muted);
}

.db-map-legend-swatch {
  width: 14px;
  height: 8px;
  border-radius: 2px;
  display: inline-block;
}

.db-attention-strip {
  margin-bottom: var(--space-lg);
  padding: 0.75rem 1rem;
  border: 1px solid rgba(245, 158, 11, 0.32);
  border-left: 3px solid var(--warning-500);
  border-radius: var(--radius-lg);
  background: var(--color-warning-light);
}

.db-attention-title {
  display: flex;
  align-items: center;
  gap: 0.45rem;
  margin: 0 0 0.375rem;
  font-size: 0.8125rem;
  font-weight: 700;
  color: var(--text-primary);
}

.db-attention-title svg {
  color: var(--warning-600);
}

[data-theme="dark"] .db-attention-title svg {
  color: var(--warning-400);
}

.db-attention-list {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.db-attention-row {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.4rem 0.5rem;
  margin: 0 -0.5rem;
  border-radius: var(--radius-md);
  text-decoration: none;
  color: inherit;
  transition: background var(--transition-fast);
}

.db-attention-row:hover {
  background: rgba(255, 255, 255, 0.45);
}

[data-theme="dark"] .db-attention-row:hover {
  background: rgba(255, 255, 255, 0.05);
}

.db-attention-label {
  flex: 1;
  min-width: 0;
  font-size: 0.8125rem;
  font-weight: 500;
  color: var(--text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.db-attention-arrow {
  color: var(--text-muted);
  flex-shrink: 0;
  transition: transform var(--transition-fast), color var(--transition-fast);
}

.db-attention-row:hover .db-attention-arrow {
  color: var(--text-primary);
  transform: rotate(45deg) translate(1px, -1px);
}

.db-attention-more {
  padding: 0.5rem 0 0;
  font-size: 0.75rem;
  color: var(--text-secondary);
  display: flex;
  gap: 1rem;
}
`;

interface PeriodTotals {
  totalClicks: number;
  uniqueClicks: number;
  botClicks: number;
  humanClicks: number;
  /** Distinct IPs, counted once over the period. */
  visitors: number;
}

interface DashboardStats extends PeriodTotals {
  totalRoutes: number;
  activeRoutes: number;
}


const formatAxisNumber = (value: number): string => {
  if (value >= 1000000) return `${(value / 1000000).toFixed(1)}M`;
  if (value >= 1000) return `${(value / 1000).toFixed(0)}k`;
  return value.toString();
};

type ChangeModifier = 'positive' | 'negative' | 'neutral';

const formatChange = (
  current: number,
  previous: number,
  periodLabel: string,
  invert = false
): { text: string; mod: ChangeModifier } => {
  if (previous === 0) {
    if (current === 0) return { text: 'No activity yet', mod: 'neutral' };
    return { text: `New vs prior ${periodLabel}`, mod: invert ? 'negative' : 'positive' };
  }
  const pct = ((current - previous) / previous) * 100;
  if (Math.abs(pct) < 0.5) return { text: `Flat vs prior ${periodLabel}`, mod: 'neutral' };
  const up = pct > 0;
  const mod: ChangeModifier = invert ? (up ? 'negative' : 'positive') : (up ? 'positive' : 'negative');
  return { text: `${up ? '+' : ''}${pct.toFixed(0)}% vs prior ${periodLabel}`, mod };
};

const ChangeIndicator: React.FC<{ current: number; previous: number; periodLabel: string; invert?: boolean }> = ({
  current,
  previous,
  periodLabel,
  invert,
}) => {
  const { text, mod } = formatChange(current, previous, periodLabel, invert);
  return (
    <div className={`stats-change ${mod}`}>
      {mod === 'positive' && <ArrowUp size={12} />}
      {mod === 'negative' && <ArrowDown size={12} />}
      {text}
    </div>
  );
};

const CustomTooltip = ({ active, payload, label }: any) => {
  if (!active || !payload?.length) return null;
  return (
    <div className="db-tooltip">
      {label != null && label !== '' && (
        <div className="db-tooltip-label">{label}</div>
      )}
      {payload.map((entry: any, i: number) => {
        const percent = entry.payload?.percent;
        return (
          <div key={i} className="db-tooltip-row">
            <span className="db-tooltip-dot" style={{ backgroundColor: entry.color || entry.fill }} />
            <span className="db-tooltip-name">{entry.name}</span>
            <span className="db-tooltip-value">
              {typeof entry.value === 'number' ? entry.value.toLocaleString() : entry.value}
              {percent != null && ` (${(percent * 100).toFixed(1)}%)`}
            </span>
          </div>
        );
      })}
    </div>
  );
};


const dateRanges = [
  { value: '24h', label: '24H', periodLabel: '24h' },
  { value: '7d', label: '7D', periodLabel: '7d' },
  { value: '30d', label: '30D', periodLabel: '30d' },
  { value: '90d', label: '90D', periodLabel: '90d' },
];

type ChartMode = 'area' | 'bar' | 'line';
type RouteSortKey = 'total_clicks' | 'unique_visitors' | 'human_clicks' | 'bot_clicks' | 'countries_reached' | 'device_types';

const Dashboard: React.FC = () => {
  const { currentWorkspaceId, workspaces } = useWorkspace();
  const analyticsPaused = useAnalyticsPaused();
  const [analytics, setAnalytics] = useState<ClickAnalytics | null>(null);
  const [stats, setStats] = useState<DashboardStats | null>(null);
  const [prevTotals, setPrevTotals] = useState<PeriodTotals | null>(null);
  const [routePerformance, setRoutePerformance] = useState<RoutePerformanceDto[]>([]);
  const [blockedRoutes, setBlockedRoutes] = useState<BlockedRouteSummaryDto[]>([]);
  const [blockedRouteCount, setBlockedRouteCount] = useState(0);
  const [attentionDomains, setAttentionDomains] = useState<DomainSummaryDto[]>([]);
  const [unverifiedDomainCount, setUnverifiedDomainCount] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [dateRange, setDateRange] = useState('7d');
  const [chartMode, setChartMode] = useState<ChartMode>('area');
  const [routeSort, setRouteSort] = useState<{ key: RouteSortKey; dir: 'asc' | 'desc' }>({
    key: 'total_clicks',
    dir: 'desc',
  });
  const [highlightedCountry, setHighlightedCountry] = useState<string | null>(null);
  // Bumped on every load so the widgets that fetch their own figures reload too.
  const [refreshKey, setRefreshKey] = useState(0);
  const insightScope = useMemo(() => ({ workspaceId: currentWorkspaceId }), [currentWorkspaceId]);

  const toggleRouteSort = (key: RouteSortKey) => {
    setRouteSort((prev) =>
      prev.key === key ? { key, dir: prev.dir === 'desc' ? 'asc' : 'desc' } : { key, dir: 'desc' }
    );
  };

  const sortedRoutes = useMemo(() => {
    const list = [...routePerformance];
    list.sort((a, b) => {
      const diff = (a[routeSort.key] ?? 0) - (b[routeSort.key] ?? 0);
      return routeSort.dir === 'desc' ? -diff : diff;
    });
    return list.slice(0, 5);
  }, [routePerformance, routeSort]);

  const maxRouteClicks = useMemo(
    () => Math.max(1, ...routePerformance.map((r) => r.total_clicks)),
    [routePerformance]
  );

  const chartStats = useMemo(() => {
    const points = analytics?.clicks_by_date || [];
    if (!points.length) return null;
    const values = points.map((p) => p.clicks);
    const total = values.reduce((sum, v) => sum + v, 0);
    const peak = Math.max(...values);
    const avg = Math.round(total / values.length);
    return { total, peak, avg };
  }, [analytics?.clicks_by_date]);

  const periodLabel = dateRanges.find((r) => r.value === dateRange)?.periodLabel || dateRange;
  const canManageConversions = workspaces.find((w) => w.id === currentWorkspaceId)?.userRole !== 'Member';
  // The same UTC days the click figures use.
  const conversionPeriod = useMemo(() => {
    const now = new Date();
    const hours = { '24h': 24, '7d': 7 * 24, '30d': 30 * 24, '90d': 90 * 24 }[dateRange] ?? 7 * 24;
    const from = new Date(now.getTime() - hours * 3_600_000);
    return { from: from.toISOString().slice(0, 10), to: now.toISOString().slice(0, 10) };
  }, [dateRange]);
  const conversions = useWorkspaceConversions(currentWorkspaceId, conversionPeriod.from, conversionPeriod.to);

  const fetchDashboardData = useCallback(async () => {
    try {
      setLoading(true);
      setRefreshKey((k) => k + 1);
      setError(null);

      const endDate = new Date();
      const startDate = new Date();

      switch (dateRange) {
        case '24h': startDate.setHours(startDate.getHours() - 24); break;
        case '7d': startDate.setDate(startDate.getDate() - 7); break;
        case '30d': startDate.setDate(startDate.getDate() - 30); break;
        case '90d': startDate.setDate(startDate.getDate() - 90); break;
      }

      const periodMs = endDate.getTime() - startDate.getTime();
      const prevEndDate = new Date(startDate.getTime());
      const prevStartDate = new Date(startDate.getTime() - periodMs);

      const fromDate = startDate.toISOString().split('T')[0];
      const toDate = endDate.toISOString().split('T')[0];
      const prevFromDate = prevStartDate.toISOString().split('T')[0];
      const prevToDate = prevEndDate.toISOString().split('T')[0];

      const workspaceStatsPromise = currentWorkspaceId
        ? apiService.workspaces.getStats(currentWorkspaceId)
        : Promise.resolve({
            workspaceId: '',
            routeCount: 0,
            activeRouteCount: 0,
            blockedRouteCount: 0,
            memberCount: 0,
            blockedRoutes: [],
          });

      const [
        dailyStats,
        geographicStats,
        deviceStats,
        browserStats,
        routePerf,
        workspaceStats,
        domainsAttention,
        prevSummary,
        summary,
      ] = await Promise.all([
        apiService.clickstream.getDailyStats({ fromDate, toDate, workspaceId: currentWorkspaceId ?? undefined }),
        apiService.clickstream.getGeographicStats({ fromDate, toDate, workspaceId: currentWorkspaceId ?? undefined }),
        apiService.clickstream.getDeviceStats({ fromDate, toDate, workspaceId: currentWorkspaceId ?? undefined }),
        apiService.clickstream.getBrowserStats({ fromDate, toDate, workspaceId: currentWorkspaceId ?? undefined }),
        apiService.clickstream.getRoutePerformance({ fromDate, toDate, limit: 10, workspaceId: currentWorkspaceId ?? undefined }),
        workspaceStatsPromise,
        apiService.domains.getAttention(),
        apiService.clickstream.getSummaryStats({ fromDate: prevFromDate, toDate: prevToDate, workspaceId: currentWorkspaceId ?? undefined }),
        apiService.clickstream.getSummaryStats({ fromDate, toDate, workspaceId: currentWorkspaceId ?? undefined }),
      ]);

      const toTotals = (s: SummaryStatsDto): PeriodTotals => ({
        totalClicks: s.total_clicks,
        uniqueClicks: s.unique_clicks,
        botClicks: s.bot_clicks,
        humanClicks: s.human_clicks,
        visitors: s.visitors,
      });

      const totals = toTotals(summary);

      const analyticsData: ClickAnalytics = {
        total_clicks: totals.totalClicks,
        unique_clicks: totals.uniqueClicks,
        clicks_by_date: dailyStats.map(stat => ({
          date: new Date(stat.date).toLocaleDateString('en-US', { month: 'short', day: 'numeric' }),
          clicks: stat.total_clicks,
        })),
        clicks_by_device: clicksByDeviceType(deviceStats).map(({ type, name, clicks }) => ({
          device: name,
          type,
          clicks,
        })),
        clicks_by_country: clicksByCountry(geographicStats, 10).map(({ name, clicks }) => ({ country: name, clicks })),
        clicks_by_browser: clicksByBrowser(browserStats, 8).map(({ name, clicks }) => ({ browser: name, clicks })),
      };

      setAnalytics(analyticsData);
      setRoutePerformance(routePerf);
      setPrevTotals(toTotals(prevSummary));
      setBlockedRoutes(workspaceStats.blockedRoutes);
      setBlockedRouteCount(workspaceStats.blockedRouteCount);
      setAttentionDomains(domainsAttention.domains);
      setUnverifiedDomainCount(domainsAttention.unverifiedCount);

      setStats({
        totalClicks: totals.totalClicks,
        uniqueClicks: totals.uniqueClicks,
        botClicks: totals.botClicks,
        humanClicks: totals.humanClicks,
        visitors: totals.visitors,
        totalRoutes: workspaceStats.routeCount,
        activeRoutes: workspaceStats.activeRouteCount,
      });
    } catch (err: any) {
      console.error('Failed to fetch dashboard data:', err);
      const errorMessage = err.response?.data?.message || err.message || 'Failed to load dashboard data. Please try again.';
      setError(errorMessage);
    } finally {
      setLoading(false);
    }
  }, [dateRange, currentWorkspaceId]);

  useEffect(() => {
    fetchDashboardData();
  }, [fetchDashboardData]);

  useEffect(() => {
    const isInputFocused = () => {
      const el = document.activeElement as HTMLElement | null;
      if (!el || el === document.body) return false;
      const tag = el.tagName;
      return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable;
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.altKey && e.key.toLowerCase() === 'r' && !isInputFocused()) {
        fetchDashboardData();
        e.preventDefault();
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [fetchDashboardData]);

  if (analyticsPaused) {
    return (
      <div className="container">
        <style>{dashboardStyles}</style>
        <div className="page-header">
          <div className="page-title-section">
            <h1 className="page-title">Dashboard</h1>
            <p className="page-subtitle">Overview of your link performance and analytics</p>
          </div>
        </div>
        <AnalyticsPausedPanel pause={analyticsPaused} />
      </div>
    );
  }

  if (loading && !analytics) {
    return <div className="container"><LoadingSpinner message="Loading dashboard..." /></div>;
  }

  if (error && !analytics) {
    return (
      <div className="container">
        <style>{dashboardStyles}</style>
        <div className="card" style={{ padding: '2rem', textAlign: 'center', borderColor: 'var(--color-error)' }}>
          <h3 className="status-error" style={{ margin: '0 0 0.5rem 0' }}>Error Loading Dashboard</h3>
          <p style={{ color: 'var(--text-secondary)', margin: '0 0 1rem 0' }}>{error}</p>
          <button className="btn btn-primary" onClick={fetchDashboardData}>
            <RefreshCw size={16} />
            Retry
          </button>
        </div>
      </div>
    );
  }

  const humanRate = stats && stats.totalClicks > 0
    ? ((stats.humanClicks / stats.totalClicks) * 100).toFixed(0)
    : '0';
  const botRate = stats && stats.totalClicks > 0
    ? ((stats.botClicks / stats.totalClicks) * 100).toFixed(0)
    : '0';
  const uniqueRate = stats && stats.totalClicks > 0
    ? ((stats.uniqueClicks / stats.totalClicks) * 100).toFixed(1)
    : '0';


  const needsAttentionCount = blockedRouteCount + unverifiedDomainCount;

  return (
    <>
      <style>{dashboardStyles}</style>
      <div className="container">
        {/* Page Header */}
        <div className="page-header">
          <div className="page-title-section">
            <h1 className="page-title">Dashboard</h1>
            <p className="page-subtitle">Overview of your link performance and analytics</p>
          </div>
        </div>

        {/* Toolbar */}
        <div className="toolbar">
          <div className="toolbar-section">
            <div className="range-group">
              {dateRanges.map((r) => (
                <button
                  key={r.value}
                  className={`range-btn ${dateRange === r.value ? 'active' : ''}`}
                  onClick={() => setDateRange(r.value)}
                >
                  {r.label}
                </button>
              ))}
            </div>
            <RefreshButton onClick={fetchDashboardData} loading={loading} label="Refresh dashboard" />
          </div>
        </div>

        <div className={loading ? 'content-refreshing' : undefined} aria-busy={loading}>
        {/* Stats Grid */}
        <div className="stats-grid">
          <div className="stats-card">
            <div className="stats-icon primary">
              <MousePointerClick />
            </div>
            <div className="stats-content">
              <div className="stats-value">{stats?.totalClicks.toLocaleString() || 0}</div>
              <div className="stats-label">Clicks</div>
              {stats && prevTotals && (
                <ChangeIndicator current={stats.totalClicks} previous={prevTotals.totalClicks} periodLabel={periodLabel} />
              )}
            </div>
          </div>

          <div className="stats-card" title="A visitor's first click on a route within 30 minutes">
            <div className="stats-icon success">
              <Layers />
            </div>
            <div className="stats-content">
              <div className="stats-value" data-testid="dashboard-sessions">{stats?.uniqueClicks.toLocaleString() || 0}</div>
              <div className="stats-label">Sessions</div>
              {stats && prevTotals && (
                <ChangeIndicator current={stats.uniqueClicks} previous={prevTotals.uniqueClicks} periodLabel={periodLabel} />
              )}
            </div>
          </div>

          <div className="stats-card" title="Distinct visitors (IP addresses), each counted once over the period">
            <div className="stats-icon info">
              <Users />
            </div>
            <div className="stats-content">
              <div className="stats-value" data-testid="dashboard-visitors">{stats?.visitors.toLocaleString() || 0}</div>
              <div className="stats-label">Visitors</div>
              {stats && prevTotals && (
                <ChangeIndicator current={stats.visitors} previous={prevTotals.visitors} periodLabel={periodLabel} />
              )}
            </div>
          </div>

          <div className="stats-card">
            <div className="stats-icon info">
              <Activity />
            </div>
            <div className="stats-content">
              <div className="stats-value">{stats?.humanClicks.toLocaleString() || 0}</div>
              <div className="stats-label">Human ({humanRate}%)</div>
              {stats && prevTotals && (
                <ChangeIndicator current={stats.humanClicks} previous={prevTotals.humanClicks} periodLabel={periodLabel} />
              )}
            </div>
          </div>

          <div className="stats-card">
            <div className="stats-icon error">
              <Bot />
            </div>
            <div className="stats-content">
              <div className="stats-value">{stats?.botClicks.toLocaleString() || 0}</div>
              <div className="stats-label">Bot ({botRate}%)</div>
              {stats && prevTotals && (
                <ChangeIndicator current={stats.botClicks} previous={prevTotals.botClicks} periodLabel={periodLabel} invert />
              )}
            </div>
          </div>

          <div className="stats-card">
            <div className="stats-icon warning">
              <Target />
            </div>
            <div className="stats-content">
              <div className="stats-value">{uniqueRate}%</div>
              <div className="stats-label">Sessions per click</div>
              <div className="stats-change neutral">Share of clicks that start a session</div>
            </div>
          </div>

          <div className="stats-card">
            <div className="stats-icon primary">
              <Globe />
            </div>
            <div className="stats-content">
              <div className="stats-value">{stats?.activeRoutes || 0}</div>
              <div className="stats-label">Active Routes</div>
              <div className="stats-change neutral">{stats?.totalRoutes || 0} total routes</div>
            </div>
          </div>
          {currentWorkspaceId && (
            <WorkspaceConversionStats conversions={conversions} periodLabel={periodLabel} />
          )}
        </div>

        {/* Needs Attention: only when something does */}
        {needsAttentionCount > 0 && (
          <section className="db-attention-strip" aria-label="Needs attention">
            <h3 className="db-attention-title">
              <AlertTriangle size={14} />
              Needs Attention
            </h3>
            <div className="db-attention-list">
                    {blockedRoutes.map((route) => (
                      <Link key={route.id} to={`/routes/${encodeURIComponent(route.id)}`} className="db-attention-row">
                        <span className="badge badge-error">
                          <Ban size={12} style={{ marginRight: 4 }} />
                          Blocked
                        </span>
                        <span className="db-attention-label">{route.link}</span>
                        <ArrowUp size={14} className="db-attention-arrow" style={{ transform: 'rotate(45deg)' }} />
                      </Link>
                    ))}
                    {attentionDomains.map((domain) => (
                      <Link key={domain.id} to="/domains" className="db-attention-row">
                        <span className={`badge ${domain.verificationStatus === 'Failed' ? 'badge-error' : 'badge-warning'}`}>
                          <ShieldAlert size={12} style={{ marginRight: 4 }} />
                          {domain.verificationStatus}
                        </span>
                        <span className="db-attention-label">{domain.name}</span>
                        <ArrowUp size={14} className="db-attention-arrow" style={{ transform: 'rotate(45deg)' }} />
                      </Link>
                    ))}
                    {(blockedRouteCount > blockedRoutes.length || unverifiedDomainCount > attentionDomains.length) && (
                      <div className="db-attention-more">
                        {blockedRouteCount > blockedRoutes.length && (
                          <span>+{blockedRouteCount - blockedRoutes.length} more blocked route(s)</span>
                        )}
                        {unverifiedDomainCount > attentionDomains.length && (
                          <span>+{unverifiedDomainCount - attentionDomains.length} more domain(s)</span>
                        )}
                      </div>
                    )}
            </div>
          </section>
        )}

        <ConversionsOffer conversions={conversions} canManage={canManageConversions} />

        {/* Clicks Over Time - Full Width */}
        <div className="section">
          <div className="chart-card">
            <div className="chart-header chart-header-split">
              <div>
                <h3 className="chart-title">
                  <BarChart3 size={16} />
                  Clicks Over Time
                </h3>
                <p className="chart-desc">Daily click trends for the selected period</p>
              </div>
              <div className="db-chart-controls">
                {chartStats && chartStats.total > 0 && (
                  <div className="db-chart-summary" aria-label="Chart summary">
                    <span className="db-metric-chip">Peak <strong>{chartStats.peak.toLocaleString()}</strong></span>
                    <span className="db-metric-chip">Avg <strong>{chartStats.avg.toLocaleString()}/day</strong></span>
                  </div>
                )}
                <div className="db-mode-toggle" role="group" aria-label="Chart type">
                  <button
                    type="button"
                    className={`db-mode-btn ${chartMode === 'area' ? 'active' : ''}`}
                    onClick={() => setChartMode('area')}
                    aria-pressed={chartMode === 'area'}
                    title="Area chart"
                  >
                    <Activity size={13} />
                    Area
                  </button>
                  <button
                    type="button"
                    className={`db-mode-btn ${chartMode === 'bar' ? 'active' : ''}`}
                    onClick={() => setChartMode('bar')}
                    aria-pressed={chartMode === 'bar'}
                    title="Bar chart"
                  >
                    <BarChart3 size={13} />
                    Bar
                  </button>
                  <button
                    type="button"
                    className={`db-mode-btn ${chartMode === 'line' ? 'active' : ''}`}
                    onClick={() => setChartMode('line')}
                    aria-pressed={chartMode === 'line'}
                    title="Line chart"
                  >
                    <TrendingUp size={13} />
                    Line
                  </button>
                </div>
              </div>
            </div>
            <div className="chart-body" style={{ height: '300px' }}>
              <ResponsiveContainer width="100%" height="100%">
                {chartMode === 'bar' ? (
                  <BarChart data={analytics?.clicks_by_date || []}>
                    <CartesianGrid strokeDasharray="3 3" stroke="var(--border-primary)" vertical={false} />
                    <XAxis
                      dataKey="date"
                      stroke="var(--text-muted)"
                      fontSize={11}
                      tickLine={false}
                      axisLine={false}
                      interval="preserveStartEnd"
                      minTickGap={16}
                    />
                    <YAxis
                      stroke="var(--text-muted)"
                      fontSize={11}
                      tickLine={false}
                      axisLine={false}
                      width={45}
                      tickFormatter={formatAxisNumber}
                    />
                    <Tooltip content={<CustomTooltip />} cursor={{ fill: 'var(--color-primary-alpha)' }} />
                    <Bar
                      dataKey="clicks"
                      name="Clicks"
                      fill="var(--primary-500)"
                      radius={[6, 6, 0, 0]}
                      maxBarSize={42}
                    />
                  </BarChart>
                ) : chartMode === 'line' ? (
                  <LineChart data={analytics?.clicks_by_date || []}>
                    <CartesianGrid strokeDasharray="3 3" stroke="var(--border-primary)" vertical={false} />
                    <XAxis
                      dataKey="date"
                      stroke="var(--text-muted)"
                      fontSize={11}
                      tickLine={false}
                      axisLine={false}
                      interval="preserveStartEnd"
                      minTickGap={16}
                    />
                    <YAxis
                      stroke="var(--text-muted)"
                      fontSize={11}
                      tickLine={false}
                      axisLine={false}
                      width={45}
                      tickFormatter={formatAxisNumber}
                    />
                    <Tooltip content={<CustomTooltip />} />
                    <Line
                      type="monotone"
                      dataKey="clicks"
                      name="Clicks"
                      stroke="var(--primary-500)"
                      strokeWidth={2.5}
                      dot={{ r: 3, fill: 'var(--bg-elevated)', stroke: 'var(--primary-500)', strokeWidth: 2 }}
                      activeDot={{ r: 5, fill: 'var(--primary-500)', stroke: 'var(--bg-elevated)', strokeWidth: 2 }}
                    />
                  </LineChart>
                ) : (
                  <AreaChart data={analytics?.clicks_by_date || []}>
                    <defs>
                      <linearGradient id="clicksGradient" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0%" stopColor="#3b82f6" stopOpacity={0.22} />
                        <stop offset="100%" stopColor="#3b82f6" stopOpacity={0} />
                      </linearGradient>
                    </defs>
                    <CartesianGrid strokeDasharray="3 3" stroke="var(--border-primary)" vertical={false} />
                    <XAxis
                      dataKey="date"
                      stroke="var(--text-muted)"
                      fontSize={11}
                      tickLine={false}
                      axisLine={false}
                      interval="preserveStartEnd"
                      minTickGap={16}
                    />
                    <YAxis
                      stroke="var(--text-muted)"
                      fontSize={11}
                      tickLine={false}
                      axisLine={false}
                      width={45}
                      tickFormatter={formatAxisNumber}
                    />
                    <Tooltip content={<CustomTooltip />} />
                    <Area
                      type="monotone"
                      dataKey="clicks"
                      name="Clicks"
                      stroke="var(--primary-500)"
                      fill="url(#clicksGradient)"
                      strokeWidth={2.25}
                      dot={false}
                      activeDot={{ r: 5, fill: 'var(--primary-500)', stroke: 'var(--bg-elevated)', strokeWidth: 2 }}
                    />
                  </AreaChart>
                )}
              </ResponsiveContainer>
            </div>
          </div>
        </div>

        {/* Top Performing Routes */}
        <div className="section">
          <div className="chart-card">
            <div className="chart-header chart-header-split">
              <div>
                <h3 className="chart-title">
                  <Target size={16} />
                  Top Performing Routes
                </h3>
                <p className="chart-desc">Routes ranked by performance — click a column to sort</p>
              </div>
              {routePerformance.length > 0 && (
                <Link to="/routes" className="btn btn-outline btn-xs">
                  View all routes
                </Link>
              )}
            </div>
            <div className="table-container">
              <div className="table-wrapper">
                {sortedRoutes.length > 0 ? (
                  <table className="unified-table">
                    <thead>
                      <tr>
                        <th style={{ width: '40px' }}>#</th>
                        <th>Domain</th>
                        <th>Route</th>
                        {([
                          ['total_clicks', 'Clicks'],
                          ['unique_visitors', 'Sessions'],
                          ['human_clicks', 'Human'],
                          ['bot_clicks', 'Bot'],
                          ['countries_reached', 'Countries'],
                          ['device_types', 'Devices'],
                        ] as [RouteSortKey, string][]).map(([key, label]) => {
                          const isActive = routeSort.key === key;
                          return (
                            <th key={key}>
                              <button
                                type="button"
                                className={`db-sort-btn ${isActive ? 'active' : ''}`}
                                onClick={() => toggleRouteSort(key)}
                                aria-label={`Sort by ${label}`}
                              >
                                {label}
                                {isActive ? (
                                  routeSort.dir === 'desc' ? <ArrowDown size={12} /> : <ArrowUp size={12} />
                                ) : (
                                  <ArrowUpDown size={12} style={{ opacity: 0.45 }} />
                                )}
                              </button>
                            </th>
                          );
                        })}
                      </tr>
                    </thead>
                    <tbody>
                      {sortedRoutes.map((route, idx) => (
                        <tr key={route.route_id}>
                          <td>
                            <span className={`db-rank-pill ${idx < 3 ? `top-${idx + 1}` : ''}`}>
                              {idx + 1}
                            </span>
                          </td>
                          <td className="table-cell-secondary">{route.route_domain_name ?? '—'}</td>
                          <td className="table-cell-primary">
                            <Link to={`/routes/${encodeURIComponent(route.route_id)}`} className="db-route-link">
                              <span>{route.route_name ?? '—'}</span>
                              <ExternalLink size={12} aria-hidden="true" />
                            </Link>
                          </td>
                          <td className="db-clicks-cell">
                            <span className="table-metric-large">{route.total_clicks.toLocaleString()}</span>
                            <div className="db-clicks-bar" aria-hidden="true">
                              <div
                                className="db-clicks-bar-fill"
                                style={{ width: `${Math.max(4, (route.total_clicks / maxRouteClicks) * 100)}%` }}
                              />
                            </div>
                          </td>
                          <td className="table-cell-text">{route.unique_visitors.toLocaleString()}</td>
                          <td className="status-success">{route.human_clicks.toLocaleString()}</td>
                          <td className="status-error">{route.bot_clicks.toLocaleString()}</td>
                          <td className="table-cell-muted">{route.countries_reached}</td>
                          <td className="table-cell-muted">{route.device_types}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                ) : (
                  <div className="table-empty">
                    <div className="table-empty-icon">
                      <Target />
                    </div>
                    <div className="table-empty-title">No route performance data</div>
                    <div className="table-empty-description">Nothing for the selected period yet.</div>
                  </div>
                )}
              </div>
            </div>
          </div>
        </div>

        {/* Sources and countries */}
        <div className="section-row two-cols">
          <TrafficSources scope={insightScope} range={dateRange} refreshKey={refreshKey} />
          <div className="chart-card">
            <div className="chart-header">
              <h3 className="chart-title">
                <Globe size={16} />
                Top Countries
              </h3>
              <p className="chart-desc">By click volume</p>
            </div>
            <div className="chart-body">
              {(analytics?.clicks_by_country || []).length > 0 ? (
                <div className="db-country-list">
                  {(analytics?.clicks_by_country || []).map((country: any, index: number) => {
                    const totalClicks = stats?.totalClicks || 1;
                    const percentage = Math.round((country.clicks / totalClicks) * 100);
                    const countryKey = getCountryTopologyKey(country.country);
                    const isHighlighted = !!highlightedCountry && highlightedCountry === countryKey;
                    return (
                      <div
                        key={country.country}
                        className={`db-country-row ${isHighlighted ? 'highlighted' : ''}`}
                        onMouseEnter={() => setHighlightedCountry(countryKey)}
                        onMouseLeave={() => setHighlightedCountry(null)}
                      >
                        <span className={`db-country-rank ${index < 3 ? `top-${index + 1}` : ''}`}>
                          {index + 1}
                        </span>
                        <span className="db-country-name">{country.country}</span>
                        <div className="db-country-bar-wrap">
                          <div className="db-country-bar">
                            <div
                              className="db-country-bar-fill"
                              style={{ width: `${percentage}%` }}
                            />
                          </div>
                        </div>
                        <span className="db-country-value">{country.clicks.toLocaleString()}</span>
                        <span className="db-country-pct">{percentage}%</span>
                      </div>
                    );
                  })}
                </div>
              ) : (
                <div className="empty-state">
                  <div className="empty-state-icon">
                    <Globe />
                  </div>
                  <p>No geographic data available</p>
                </div>
              )}
            </div>
          </div>
        </div>

        {/* Destinations and conversions; either takes the row alone */}
        <div className="section-row two-cols">
          <TopDestinations scope={insightScope} range={dateRange} refreshKey={refreshKey} />
          <ConversionsTile conversions={conversions} />
        </div>

        {/* Devices and browsers */}
        <div className="section-row two-cols">
          <DeviceBars
            devices={(analytics?.clicks_by_device ?? []).map((d) => ({
              label: d.device,
              clicks: d.clicks,
              icon: deviceTypeIcon(d.type ?? 'unknown'),
            }))}
          />
          <BrowserBars browsers={analytics?.clicks_by_browser ?? []} />
        </div>

        {dateRange !== '24h' && (
          <div className="section">
            <ActivityHeatmap scope={insightScope} range={dateRange} refreshKey={refreshKey} />
          </div>
        )}

        {/* Geographic Distribution */}
        <div className="section">
          <div className="chart-card">
            <div className="chart-header chart-header-split">
              <div>
                <h3 className="chart-title">
                  <Globe size={16} />
                  Geographic Distribution
                </h3>
                <p className="chart-desc">Hover a country or list row to inspect click volume</p>
              </div>
              <div className="db-map-legend" aria-hidden="true">
                <span>Low</span>
                <span className="db-map-legend-swatch" style={{ background: '#93c5fd' }} />
                <span className="db-map-legend-swatch" style={{ background: '#60a5fa' }} />
                <span className="db-map-legend-swatch" style={{ background: '#3b82f6' }} />
                <span className="db-map-legend-swatch" style={{ background: '#2563eb' }} />
                <span className="db-map-legend-swatch" style={{ background: '#1e3a8a' }} />
                <span>High</span>
              </div>
            </div>
            <div className="chart-body">
              <WorldMap
                data={(analytics?.clicks_by_country || []).map(country => {
                  const totalClicks = stats?.totalClicks || 1;
                  return {
                    name: country.country,
                    clicks: country.clicks,
                    percentage: parseFloat(((country.clicks / totalClicks) * 100).toFixed(2))
                  };
                })}
                height={300}
                highlightedCountry={highlightedCountry}
                onCountryHover={setHighlightedCountry}
              />
            </div>
          </div>
        </div>
        </div>
      </div>
    </>
  );
};

export default Dashboard;
