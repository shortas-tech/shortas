import React, { useState, useEffect, useCallback, useMemo } from 'react';
import { Link } from 'react-router-dom';
import { AlertTriangle, ArrowUpRight, Ban, ShieldAlert } from 'lucide-react';
import {
  apiService,
  ClickAnalytics,
  RoutePerformanceDto,
  BlockedRouteSummaryDto,
  DomainSummaryDto,
  SummaryStatsDto,
} from '../services/api';
import { clicksByBrowser, clicksByCountry, clicksByDeviceType } from '../utils/clickStats';
import { deviceTypeIcon } from './UserAgentIcons';
import { useWorkspace } from '../contexts/WorkspaceContext';
import LoadingSpinner from './LoadingSpinner';
import RangeGroup from './RangeGroup';
import RefreshButton from './RefreshButton';
import { LoadError } from './LedgerSection';
import ConversionsTile from './conversions/ConversionsTile';
import { ConversionsOffer, WorkspaceConversionStats } from './conversions/ConversionStats';
import { ChangeModifier } from './conversions/analyticsFormat';
import { useWorkspaceConversions } from './conversions/useConversions';
import Change from './analytics/Change';
import { ActivityHeatmap, BrowserBars, DeviceBars, TopDestinations, TrafficSources } from './analytics/ClickInsights';
import { GeographicDistribution, TopCountries } from './analytics/Countries';
import FiguresChart, { ChartMode, DailyPoint, dailyPoints, Figure, Metric } from './analytics/FiguresChart';
import TopRoutes from './analytics/TopRoutes';
import { useAnalyticsPaused } from '../hooks/useAnalyticsPaused';
import { AnalyticsPausedPanel } from './plans/PlanHints';
import './DesignSystem.css';
import './Dashboard.css';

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

const dateRanges = [
  { value: '24h', label: '24H', periodLabel: '24h' },
  { value: '7d', label: '7D', periodLabel: '7d' },
  { value: '30d', label: '30D', periodLabel: '30d' },
  { value: '90d', label: '90D', periodLabel: '90d' },
];

const PageTitle = () => (
  <div className="page-header">
    <div className="page-title-section">
      <h1 className="page-title">Dashboard</h1>
      <p className="page-subtitle">Overview of your link performance and analytics</p>
    </div>
  </div>
);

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
  // Kept when the period or workspace changes.
  const [metric, setMetric] = useState<Metric>('clicks');
  const [daily, setDaily] = useState<DailyPoint[]>([]);
  const [highlightedCountry, setHighlightedCountry] = useState<string | null>(null);
  // Bumped on every load so the widgets that fetch their own figures reload too.
  const [refreshKey, setRefreshKey] = useState(0);
  const insightScope = useMemo(() => ({ workspaceId: currentWorkspaceId }), [currentWorkspaceId]);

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
        clicks_by_date: dailyStats.map((stat) => ({ date: stat.date, clicks: stat.total_clicks })),
        clicks_by_device: clicksByDeviceType(deviceStats).map(({ type, name, clicks }) => ({
          device: name,
          type,
          clicks,
        })),
        clicks_by_country: clicksByCountry(geographicStats, 10).map(({ name, clicks }) => ({ country: name, clicks })),
        clicks_by_browser: clicksByBrowser(browserStats, 8).map(({ name, clicks }) => ({ browser: name, clicks })),
      };

      setAnalytics(analyticsData);
      setDaily(dailyPoints(dailyStats));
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
        <PageTitle />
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
        <PageTitle />
        <LoadError title="Error Loading Dashboard" message={error} onRetry={fetchDashboardData} />
      </div>
    );
  }

  const total = stats?.totalClicks ?? 0;
  const percentOf = (clicks: number, digits = 0) => (total > 0 ? ((clicks / total) * 100).toFixed(digits) : '0');
  const change = (key: keyof PeriodTotals, invert = false) =>
    stats && prevTotals && <Change {...formatChange(stats[key], prevTotals[key], periodLabel, invert)} />;
  const countries = (analytics?.clicks_by_country ?? []).map(({ country, clicks }) => ({ name: country, clicks }));
  const moreRoutes = blockedRouteCount - blockedRoutes.length;
  const moreDomains = unverifiedDomainCount - attentionDomains.length;

  return (
    <div className="container">
      <PageTitle />
      <div className="toolbar">
        <div className="toolbar-section">
          <RangeGroup options={dateRanges} value={dateRange} onChange={setDateRange} />
          <RefreshButton onClick={fetchDashboardData} loading={loading} label="Refresh dashboard" />
        </div>
      </div>

      <div className={loading ? 'content-refreshing' : undefined} aria-busy={loading}>
        {blockedRouteCount + unverifiedDomainCount > 0 && (
          <section className="db-attention" aria-label="Needs attention">
            <h3 className="db-attention-title">
              <AlertTriangle size={14} aria-hidden="true" />
              Needs Attention
            </h3>
            <ul>
              {blockedRoutes.map((route) => (
                <li key={route.id}>
                  <Link to={`/routes/${encodeURIComponent(route.id)}`}>
                    <span className="status-label bad"><Ban size={12} aria-hidden="true" />Blocked</span>
                    <span className="address">{route.link}</span>
                    <ArrowUpRight size={14} aria-hidden="true" />
                  </Link>
                </li>
              ))}
              {attentionDomains.map((domain) => (
                <li key={domain.id}>
                  <Link to="/domains">
                    <span className={`status-label ${domain.verificationStatus === 'Failed' ? 'bad' : 'wait'}`}>
                      <ShieldAlert size={12} aria-hidden="true" />
                      {domain.verificationStatus}
                    </span>
                    <span className="address">{domain.name}</span>
                    <ArrowUpRight size={14} aria-hidden="true" />
                  </Link>
                </li>
              ))}
              {moreRoutes > 0 && <li>+{moreRoutes} more blocked route(s)</li>}
              {moreDomains > 0 && <li>+{moreDomains} more domain(s)</li>}
            </ul>
          </section>
        )}

        <ConversionsOffer conversions={conversions} canManage={canManageConversions} />

        <FiguresChart
          lead={[{ metric: 'clicks', label: 'Clicks', value: total.toLocaleString(), children: change('totalClicks') }]}
          leadExtra={currentWorkspaceId && <WorkspaceConversionStats conversions={conversions} periodLabel={periodLabel} />}
          row={[
            {
              metric: 'sessions',
              label: 'Sessions',
              value: (stats?.uniqueClicks ?? 0).toLocaleString(),
              title: "A visitor's first click on a route within 30 minutes",
              testId: 'dashboard-sessions',
              children: change('uniqueClicks'),
            },
            {
              metric: 'visitors',
              label: 'Visitors',
              value: (stats?.visitors ?? 0).toLocaleString(),
              title: 'Distinct visitors (IP addresses), each counted once over the period',
              testId: 'dashboard-visitors',
              children: change('visitors'),
            },
            {
              metric: 'human',
              label: `Human (${percentOf(stats?.humanClicks ?? 0)}%)`,
              value: (stats?.humanClicks ?? 0).toLocaleString(),
              children: change('humanClicks'),
            },
            {
              metric: 'bot',
              label: `Bot (${percentOf(stats?.botClicks ?? 0)}%)`,
              value: (stats?.botClicks ?? 0).toLocaleString(),
              children: change('botClicks', true),
            },
          ]}
          rowExtra={
            <>
              <Figure label="Sessions per click" value={`${percentOf(stats?.uniqueClicks ?? 0, 1)}%`}>
                <span className="figure-note">Share of clicks that start a session</span>
              </Figure>
              <Figure label="Active Routes" value={stats?.activeRoutes ?? 0}>
                <span className="figure-note">{stats?.totalRoutes ?? 0} total routes</span>
              </Figure>
            </>
          }
          daily={daily}
          scope="for the selected period"
          metric={metric}
          onMetricChange={setMetric}
          mode={chartMode}
          onModeChange={setChartMode}
        />

        <TopRoutes routes={routePerformance} />

        <div className="ledger-pair">
          <TrafficSources scope={insightScope} range={dateRange} refreshKey={refreshKey} />
          <TopCountries
            countries={countries}
            totalClicks={total}
            highlighted={highlightedCountry}
            onHighlight={setHighlightedCountry}
          />
        </div>

        {/* Either takes the row alone */}
        <div className="ledger-pair">
          <TopDestinations scope={insightScope} range={dateRange} refreshKey={refreshKey} />
          <ConversionsTile conversions={conversions} />
        </div>

        <div className="ledger-pair">
          <DeviceBars
            devices={(analytics?.clicks_by_device ?? []).map((d) => ({
              label: d.device,
              clicks: d.clicks,
              icon: deviceTypeIcon(d.type ?? 'unknown'),
            }))}
          />
          <BrowserBars browsers={analytics?.clicks_by_browser ?? []} />
        </div>

        {dateRange !== '24h' && <ActivityHeatmap scope={insightScope} range={dateRange} refreshKey={refreshKey} />}

        <GeographicDistribution
          countries={countries}
          totalClicks={total}
          highlighted={highlightedCountry}
          onHighlight={setHighlightedCountry}
        />
      </div>
    </div>
  );
};

export default Dashboard;
