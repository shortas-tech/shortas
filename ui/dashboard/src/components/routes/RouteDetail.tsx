import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  Edit,
  BarChart3,
  TrendingUp,
  Layers,
  RefreshCw,
  MousePointer,
  Users,
  Activity,
  Bot,
  Globe,
  Copy,
  Check,
  ExternalLink,
  QrCode,
} from 'lucide-react';
import {
  XAxis,
  YAxis,
  Tooltip,
  ResponsiveContainer,
  AreaChart,
  Area,
  BarChart,
  Bar,
  LineChart,
  Line,
  CartesianGrid
} from 'recharts';
import { apiService, RouteDto, WorkspaceDto } from '../../services/api';
import { clicksByBrowser, clicksByCountry } from '../../utils/clickStats';
import { getCountryTopologyKey } from '../../utils/countries';
import LoadingSpinner from '../LoadingSpinner';
import { blockNote, displayDest, shortUrl } from './routeHelpers';
import RefreshButton from '../RefreshButton';
import WorldMap from '../WorldMap';
import RouteConversions from '../conversions/RouteConversions';
import { RouteConversionStat } from '../conversions/ConversionStats';
import { useRouteConversions } from '../conversions/useConversions';
import { deviceTypeIcon } from '../UserAgentIcons';
import { classifyDeviceType } from '../../utils/deviceType';
import { ActivityHeatmap, BrowserBars, DeviceBars, RouteVariants, TopDestinations, TrafficSources } from '../analytics/ClickInsights';
import { AnalyticsPausedPanel } from '../plans/PlanHints';
import { AnalyticsPause } from '../../hooks/useAnalyticsPaused';



const formatAxisNumber = (value: number): string => {
  if (value >= 1000000) return `${(value / 1000000).toFixed(1)}M`;
  if (value >= 1000) return `${(value / 1000).toFixed(0)}k`;
  return value.toString();
};

const CustomTooltip = ({ active, payload, label }: any) => {
  if (!active || !payload?.length) return null;
  return (
    <div className="rs-tooltip">
      {label != null && label !== '' && (
        <div className="rs-tooltip-label">{label}</div>
      )}
      {payload.map((entry: any, i: number) => {
        const percent = entry.payload?.percent;
        return (
          <div key={i} className="rs-tooltip-row">
            <span className="rs-tooltip-dot" style={{ backgroundColor: entry.color || entry.fill }} />
            <span className="rs-tooltip-name">{entry.name}</span>
            <span className="rs-tooltip-value">
              {typeof entry.value === 'number' ? entry.value.toLocaleString() : entry.value}
              {percent != null && ` (${(percent * 100).toFixed(1)}%)`}
            </span>
          </div>
        );
      })}
    </div>
  );
};


interface RouteDetailProps {
  route: RouteDto;
  readOnly: boolean;
  workspaceId: string | null;
  workspaces: WorkspaceDto[];
  analyticsPaused: AnalyticsPause | null;
  onEdit: (route: RouteDto) => void;
  onQr: (route: RouteDto) => void;
}

/** Copies `text`, confirming on the button for two seconds. */
const CopyButton: React.FC<{ text: string; label: string }> = ({ text, label }) => {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const t = setTimeout(() => setCopied(false), 2000);
    return () => clearTimeout(t);
  }, [copied]);
  return (
    <button
      type="button"
      className={`rd-icon-btn${copied ? ' copied' : ''}`}
      aria-label={copied ? 'Copied' : label}
      title={copied ? 'Copied' : label}
      onClick={async () => {
        try {
          await navigator.clipboard.writeText(text);
          setCopied(true);
        } catch (err) {
          console.error('Failed to copy:', err);
        }
      }}
    >
      {copied ? <Check size={14} /> : <Copy size={14} />}
    </button>
  );
};

/** A route's analytics: header with its link and destination, stats and charts. */
const RouteDetail: React.FC<RouteDetailProps> = ({
  route: selectedRoute,
  readOnly,
  workspaceId: currentWorkspaceId,
  workspaces,
  analyticsPaused,
  onEdit,
  onQr,
}) => {
  const [analytics, setAnalytics] = useState<any>(null);
  const [analyticsLoading, setAnalyticsLoading] = useState(false);
  const [analyticsFailed, setAnalyticsFailed] = useState(false);
  // Bumped on every load so the widgets that fetch their own figures reload too.
  const [refreshKey, setRefreshKey] = useState(0);
  const [timeRange, setTimeRange] = useState('7d');
  const [chartMode, setChartMode] = useState<'area' | 'bar' | 'line'>('area');
  const [highlightedCountry, setHighlightedCountry] = useState<string | null>(null);
  // Only the latest request may update the view: switching routes quickly
  // must not let a slower answer for an earlier route overwrite it.
  const requestRef = useRef(0);

  const fetchAnalytics = useCallback(async (route: Pick<RouteDto, 'id'>) => {
    const request = ++requestRef.current;
    try {
      setAnalyticsLoading(true);
      setRefreshKey((k) => k + 1);

      const endDate = new Date();
      const startDate = new Date();

      switch (timeRange) {
        case '24h': startDate.setHours(startDate.getHours() - 24); break;
        case '7d': startDate.setDate(startDate.getDate() - 7); break;
        case '30d': startDate.setDate(startDate.getDate() - 30); break;
        case '90d': startDate.setDate(startDate.getDate() - 90); break;
      }

      const fromDate = startDate.toISOString().split('T')[0];
      const toDate = endDate.toISOString().split('T')[0];

      const [dailyStats, geographicStats, deviceStats, browserStats, summary] = await Promise.all([
        apiService.clickstream.getDailyStats({ routeId: route.id, fromDate, toDate }),
        apiService.clickstream.getGeographicStats({ routeId: route.id, fromDate, toDate }),
        apiService.clickstream.getDeviceStats({ routeId: route.id, fromDate, toDate }),
        apiService.clickstream.getBrowserStats({ routeId: route.id, fromDate, toDate }),
        apiService.clickstream.getSummaryStats({ routeId: route.id, fromDate, toDate }),
      ]);

      const totals = {
        totalClicks: summary.total_clicks,
        sessions: summary.unique_clicks,
        visitors: summary.visitors,
        botClicks: summary.bot_clicks,
        humanClicks: summary.human_clicks,
      };


      const analyticsData = {
        totalClicks: totals.totalClicks,
        sessions: totals.sessions,
        visitors: totals.visitors,
        humanClicks: totals.humanClicks,
        botClicks: totals.botClicks,
        topCountries: clicksByCountry(geographicStats, 10).map(({ name, clicks }) => ({
          name,
          clicks,
          percentage: totals.totalClicks > 0 ? Math.round((clicks / totals.totalClicks) * 100) : 0,
        })),
        topBrowsers: clicksByBrowser(browserStats, 8).map(({ name, clicks }) => ({ browser: name, clicks })),
        topDevices: deviceStats.slice(0, 8).map(stat => ({
          label: `${stat.device_family} (${stat.os_family})`,
          clicks: stat.total_clicks,
          icon: deviceTypeIcon(classifyDeviceType({ os: stat.os_family, device: stat.device_family })),
        })),
        dailyClicks: dailyStats.map(stat => ({
          date: new Date(stat.date).toLocaleDateString('en-US', { month: 'short', day: 'numeric' }),
          clicks: stat.total_clicks,
        })),
      };

      if (request === requestRef.current) {
        setAnalytics(analyticsData);
        setAnalyticsFailed(false);
      }
    } catch (err: any) {
      console.error('Failed to fetch analytics:', err);
      // Don't leave another route's figures on screen.
      if (request === requestRef.current) {
        setAnalytics(null);
        setAnalyticsFailed(true);
      }
    } finally {
      if (request === requestRef.current) setAnalyticsLoading(false);
    }
  }, [timeRange]);

  // Refetch analytics when the route id or time range changes. Keyed on the
  // id (not the object) so list refreshes don't refetch. The previous
  // figures stay, dimmed, until the new ones arrive, so moving between
  // compared routes keeps the page's height and scroll position.
  const routeId = selectedRoute.id ?? null;
  useEffect(() => {
    if (routeId) fetchAnalytics({ id: routeId });
  }, [routeId, fetchAnalytics]);

  const insightScope = useMemo(() => ({ routeId }), [routeId]);
  const conversions = useRouteConversions(currentWorkspaceId, routeId, timeRange);

  const chartStats = useMemo(() => {
    const points: { clicks: number }[] = analytics?.dailyClicks || [];
    if (!points.length) return null;
    const values = points.map((p) => p.clicks);
    const total = values.reduce((sum, v) => sum + v, 0);
    const peak = Math.max(...values);
    const avg = Math.round(total / values.length);
    return { total, peak, avg };
  }, [analytics?.dailyClicks]);

  const humanRate = analytics && analytics.totalClicks > 0
    ? `${((analytics.humanClicks / analytics.totalClicks) * 100).toFixed(0)}%`
    : null;
  const botRate = analytics && analytics.totalClicks > 0
    ? `${((analytics.botClicks / analytics.totalClicks) * 100).toFixed(0)}%`
    : null;

  return (
    <div className="analytics-content">
      <div className="analytics-header rd-header">
        <div className="route-info rd-info">
          <div className="rd-line">
            <h2 className="rd-link" title={selectedRoute.link}>{selectedRoute.link}</h2>
          </div>
          {blockNote(selectedRoute) && (
            <div className="rd-line rp-block-note" role="status" data-testid="route-block-note">
              {blockNote(selectedRoute)}
            </div>
          )}
          {selectedRoute.domain?.name && (
            <div className="rd-line rd-short-line">
              <span className="rd-short" title={shortUrl(selectedRoute)} data-testid="route-short-url">
                {displayDest(shortUrl(selectedRoute))}
              </span>
              <CopyButton text={shortUrl(selectedRoute)} label="Copy short URL" />
              <a
                className="rd-icon-btn"
                href={shortUrl(selectedRoute)}
                target="_blank"
                rel="noopener noreferrer"
                aria-label="Open short URL in a new tab"
                title="Open short URL in a new tab"
              >
                <ExternalLink size={14} />
              </a>
            </div>
          )}
          <div className="rd-line rd-dest-line">
            <span className="rd-arrow" aria-hidden="true">&rarr;</span>
            <span className="route-destination rd-dest" title={selectedRoute.dest} data-testid="route-destination">
              {selectedRoute.dest}
            </span>
            {selectedRoute.dest && (
              <>
                <CopyButton text={selectedRoute.dest} label="Copy destination" />
                <a
                  className="rd-icon-btn"
                  href={selectedRoute.dest}
                  target="_blank"
                  rel="noopener noreferrer"
                  aria-label="Open destination in a new tab"
                  title="Open destination in a new tab"
                >
                  <ExternalLink size={14} />
                </a>
              </>
            )}
          </div>
          <div className="route-actions-header">
            {!readOnly && (
              <button
                className="btn btn-outline btn-sm"
                onClick={() => onEdit(selectedRoute)}
              >
                <Edit size={16} />
                Edit Route
              </button>
            )}

            <button
              className="btn btn-outline btn-sm"
              onClick={() => onQr(selectedRoute)}
            >
              <QrCode size={16} />
              QR Code
            </button>

            <div className="range-group">
              {[
                { value: '24h', label: '24H' },
                { value: '7d', label: '7D' },
                { value: '30d', label: '30D' },
                { value: '90d', label: '90D' },
              ].map((option) => (
                <button
                  key={option.value}
                  className={`range-btn ${timeRange === option.value ? 'active' : ''}`}
                  onClick={() => setTimeRange(option.value)}
                >
                  {option.label}
                </button>
              ))}
            </div>

            <RefreshButton
              onClick={() => fetchAnalytics(selectedRoute)}
              loading={analyticsLoading}
              label="Refresh analytics"
            />
          </div>
        </div>
      </div>

      {/* Analytics Body */}
      {analyticsPaused ? (
        <div className="route-analytics-body">
          <AnalyticsPausedPanel pause={analyticsPaused} />
        </div>
      ) : analyticsLoading && !analytics ? (
        <LoadingSpinner message="Loading analytics..." />
      ) : analytics ? (
        <div
          className={`route-analytics-body${analyticsLoading ? ' content-refreshing' : ''}`}
          aria-busy={analyticsLoading}
          data-testid="route-analytics-body"
        >

          {/* Stats Cards - same style as dashboard */}
          <div className="stats-grid">
            <div className="stats-card">
              <div className="stats-icon primary">
                <MousePointer size={22} />
              </div>
              <div className="stats-content">
                <div className="stats-value" data-testid="route-total-clicks">
                  {typeof analytics.totalClicks === 'number' ? analytics.totalClicks.toLocaleString() : analytics.totalClicks || '0'}
                </div>
                <div className="stats-label">Clicks</div>
              </div>
            </div>
            <div className="stats-card" title="A visitor's first click on this route within 30 minutes">
              <div className="stats-icon success">
                <Layers size={22} />
              </div>
              <div className="stats-content">
                <div className="stats-value" data-testid="route-sessions">{analytics.sessions.toLocaleString()}</div>
                <div className="stats-label">Sessions</div>
              </div>
            </div>
            <div className="stats-card" title="Distinct visitors (IP addresses), each counted once over the period">
              <div className="stats-icon info">
                <Users size={22} />
              </div>
              <div className="stats-content">
                <div className="stats-value" data-testid="route-visitors">{analytics.visitors.toLocaleString()}</div>
                <div className="stats-label">Visitors</div>
              </div>
            </div>
            <div className="stats-card">
              <div className="stats-icon info">
                <Activity size={22} />
              </div>
              <div className="stats-content">
                <div className="stats-value">
                  {typeof analytics.humanClicks === 'number' ? analytics.humanClicks.toLocaleString() : analytics.humanClicks || '0'}
                </div>
                <div className="stats-label">{humanRate ? `Human (${humanRate})` : 'Human'}</div>
              </div>
            </div>
            <div className="stats-card">
              <div className="stats-icon error">
                <Bot size={22} />
              </div>
              <div className="stats-content">
                <div className="stats-value">
                  {typeof analytics.botClicks === 'number' ? analytics.botClicks.toLocaleString() : analytics.botClicks || '0'}
                </div>
                <div className="stats-label">{botRate ? `Bot (${botRate})` : 'Bot'}</div>
              </div>
            </div>
            <RouteConversionStat conversions={conversions} />
          </div>

          {/* Daily Clicks - Full Width Interactive Chart */}
          <div className="section">
            <div className="chart-card">
              <div className="chart-header chart-header-split">
                <div>
                  <h3 className="chart-title">
                    <BarChart3 size={16} />
                    Clicks Over Time
                  </h3>
                  <p className="chart-desc">Daily click trends for this route</p>
                </div>
                <div className="rs-chart-controls">
                  {chartStats && chartStats.total > 0 && (
                    <div className="rs-chart-summary" aria-label="Chart summary">
                      <span className="rs-metric-chip">Peak <strong>{chartStats.peak.toLocaleString()}</strong></span>
                      <span className="rs-metric-chip">Avg <strong>{chartStats.avg.toLocaleString()}/day</strong></span>
                    </div>
                  )}
                  <div className="rs-mode-toggle" role="group" aria-label="Chart type">
                    <button
                      type="button"
                      className={`rs-mode-btn ${chartMode === 'area' ? 'active' : ''}`}
                      onClick={() => setChartMode('area')}
                      aria-pressed={chartMode === 'area'}
                    >
                      <Activity size={13} />
                      Area
                    </button>
                    <button
                      type="button"
                      className={`rs-mode-btn ${chartMode === 'bar' ? 'active' : ''}`}
                      onClick={() => setChartMode('bar')}
                      aria-pressed={chartMode === 'bar'}
                    >
                      <BarChart3 size={13} />
                      Bar
                    </button>
                    <button
                      type="button"
                      className={`rs-mode-btn ${chartMode === 'line' ? 'active' : ''}`}
                      onClick={() => setChartMode('line')}
                      aria-pressed={chartMode === 'line'}
                    >
                      <TrendingUp size={13} />
                      Line
                    </button>
                  </div>
                </div>
              </div>
              <div className="chart-body" style={{ height: '280px' }}>
                <ResponsiveContainer width="100%" height="100%">
                  {chartMode === 'bar' ? (
                    <BarChart data={analytics.dailyClicks}>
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
                    <LineChart data={analytics.dailyClicks}>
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
                    <AreaChart data={analytics.dailyClicks}>
                      <defs>
                        <linearGradient id="routeClicksGradient" x1="0" y1="0" x2="0" y2="1">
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
                        fill="url(#routeClicksGradient)"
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

          <div className="section">
            <RouteVariants route={selectedRoute} workspaceId={currentWorkspaceId} range={timeRange} refreshKey={refreshKey} />
          </div>

          {/* Sources and countries */}
          <div className="section-row two-cols">
            <TrafficSources scope={insightScope} range={timeRange} refreshKey={refreshKey} />
            <div className="chart-card">
              <div className="chart-header">
                <h3 className="chart-title">
                  <Globe size={16} />
                  Top Countries
                </h3>
                <p className="chart-desc">By click volume</p>
              </div>
              <div className="chart-body">
                {analytics.topCountries.length > 0 ? (
                  <div className="rs-country-list" role="list" aria-label="Top countries">
                    {analytics.topCountries.map((country: any, index: number) => {
                      const countryKey = getCountryTopologyKey(country.name);
                      const isHighlighted = !!highlightedCountry && highlightedCountry === countryKey;
                      return (
                        <div
                          key={country.name}
                          className={`rs-country-row ${isHighlighted ? 'highlighted' : ''}`}
                          role="listitem"
                          onMouseEnter={() => setHighlightedCountry(countryKey)}
                          onMouseLeave={() => setHighlightedCountry(null)}
                        >
                          <span className={`rs-country-rank ${index < 3 ? `top-${index + 1}` : ''}`}>
                            {index + 1}
                          </span>
                          <span className="rs-country-name">{country.name}</span>
                          <div className="rs-country-bar-wrap">
                            <div className="rs-country-bar">
                              <div
                                className="rs-country-bar-fill"
                                style={{ width: `${country.percentage || 0}%` }}
                              />
                            </div>
                          </div>
                          <span className="rs-country-value">{(country.clicks || 0).toLocaleString()}</span>
                          <span className="rs-country-pct">{country.percentage || 0}%</span>
                        </div>
                      );
                    })}
                  </div>
                ) : (
                  <div className="empty-state">
                    <div className="empty-state-icon">
                      <Globe />
                    </div>
                    <p>No geographic data</p>
                  </div>
                )}
              </div>
            </div>
          </div>

          {/* Destinations and conversions; either takes the row alone, or neither shows */}
          <div className="section-row two-cols">
            <TopDestinations scope={insightScope} range={timeRange} refreshKey={refreshKey} onlyIfSeveral />
            <RouteConversions conversions={conversions} range={timeRange} />
          </div>

          {/* Devices and browsers */}
          <div className="section-row two-cols">
            <DeviceBars desc="By device and system" devices={analytics.topDevices} />
            <BrowserBars browsers={analytics.topBrowsers} />
          </div>

          {timeRange !== '24h' && (
            <div className="section">
              <ActivityHeatmap scope={insightScope} range={timeRange} refreshKey={refreshKey} />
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
                <div className="rs-map-legend" aria-hidden="true">
                  <span>Low</span>
                  <span className="rs-map-legend-swatch" style={{ background: '#93c5fd' }} />
                  <span className="rs-map-legend-swatch" style={{ background: '#60a5fa' }} />
                  <span className="rs-map-legend-swatch" style={{ background: '#3b82f6' }} />
                  <span className="rs-map-legend-swatch" style={{ background: '#2563eb' }} />
                  <span className="rs-map-legend-swatch" style={{ background: '#1e3a8a' }} />
                  <span>High</span>
                </div>
              </div>
              <div className="chart-body">
                <WorldMap
                  data={analytics.topCountries}
                  height={300}
                  highlightedCountry={highlightedCountry}
                  onCountryHover={setHighlightedCountry}
                />
              </div>
            </div>
          </div>
        </div>
      ) : analyticsFailed ? (
        <div className="route-analytics-body">
          <div className="card" role="alert" style={{ padding: '2rem', textAlign: 'center', borderColor: 'var(--color-error)' }}>
            <h3 className="status-error" style={{ margin: '0 0 0.5rem 0' }}>Analytics could not be loaded</h3>
            <p style={{ color: 'var(--text-secondary)', margin: '0 0 1rem 0' }}>
              Something went wrong while loading this route's analytics.
            </p>
            <button className="btn btn-primary" onClick={() => fetchAnalytics(selectedRoute)}>
              <RefreshCw size={16} />
              Retry
            </button>
          </div>
        </div>
      ) : (
        <LoadingSpinner message="Loading analytics..." />
      )}
    </div>
  );
};

export default RouteDetail;
