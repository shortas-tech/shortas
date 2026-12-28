import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Edit, Copy, Check, ExternalLink, QrCode } from 'lucide-react';
import { apiService, RouteDto, WorkspaceDto } from '../../services/api';
import { clicksByBrowser, clicksByCountry } from '../../utils/clickStats';
import { LoadError } from '../LedgerSection';
import LoadingSpinner from '../LoadingSpinner';
import { blockNote, displayDest, shortUrl } from './routeHelpers';
import RangeGroup from '../RangeGroup';
import RefreshButton from '../RefreshButton';
import RouteConversions from '../conversions/RouteConversions';
import { RouteConversionStat } from '../conversions/ConversionStats';
import { useRouteConversions } from '../conversions/useConversions';
import { deviceTypeIcon } from '../UserAgentIcons';
import { classifyDeviceType } from '../../utils/deviceType';
import { ActivityHeatmap, BrowserBars, DeviceBars, RouteVariants, TopDestinations, TrafficSources } from '../analytics/ClickInsights';
import { GeographicDistribution, TopCountries } from '../analytics/Countries';
import FiguresChart, { ChartMode, dailyPoints, Metric } from '../analytics/FiguresChart';
import { AnalyticsPausedPanel } from '../plans/PlanHints';
import { AnalyticsPause } from '../../hooks/useAnalyticsPaused';

const RANGES = [
  { value: '24h', label: '24H' },
  { value: '7d', label: '7D' },
  { value: '30d', label: '30D' },
  { value: '90d', label: '90D' },
];

interface RouteDetailProps {
  route: RouteDto;
  readOnly: boolean;
  /** The workspace the route is in. */
  workspaceId: string;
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
      className={`row-btn${copied ? ' copied' : ''}`}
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
  workspaceId,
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
  const [chartMode, setChartMode] = useState<ChartMode>('area');
  // Kept when the period changes and when moving between compared routes.
  const [metric, setMetric] = useState<Metric>('clicks');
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
        apiService.clickstream.getDailyStats(workspaceId, { route_id: route.id, from: fromDate, to: toDate }),
        apiService.clickstream.getGeographicStats(workspaceId, { route_id: route.id, from: fromDate, to: toDate }),
        apiService.clickstream.getDeviceStats(workspaceId, { route_id: route.id, from: fromDate, to: toDate }),
        apiService.clickstream.getBrowserStats(workspaceId, { route_id: route.id, from: fromDate, to: toDate }),
        apiService.clickstream.getSummaryStats(workspaceId, { route_id: route.id, from: fromDate, to: toDate }),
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
        topCountries: clicksByCountry(geographicStats, 10),
        topBrowsers: clicksByBrowser(browserStats, 8).map(({ name, clicks }) => ({ browser: name, clicks })),
        topDevices: deviceStats.slice(0, 8).map(stat => ({
          label: `${stat.device_family} (${stat.os_family})`,
          clicks: stat.total_clicks,
          icon: deviceTypeIcon(classifyDeviceType({ os: stat.os_family, device: stat.device_family })),
        })),
        daily: dailyPoints(dailyStats),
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
  }, [timeRange, workspaceId]);

  // Refetch analytics when the route id or time range changes. Keyed on the
  // id (not the object) so list refreshes don't refetch. The previous
  // figures stay, dimmed, until the new ones arrive, so moving between
  // compared routes keeps the page's height and scroll position.
  const routeId = selectedRoute.id ?? null;
  useEffect(() => {
    if (routeId) fetchAnalytics({ id: routeId });
  }, [routeId, fetchAnalytics]);

  const insightScope = useMemo(() => ({ workspaceId, routeId }), [workspaceId, routeId]);
  const conversions = useRouteConversions(workspaceId, routeId, timeRange);

  const percentOf = (clicks: number) =>
    analytics?.totalClicks > 0 ? ` (${((clicks / analytics.totalClicks) * 100).toFixed(0)}%)` : '';

  return (
    <>
      <div className="rd-header">
          <h1 className="page-title rd-link" title={selectedRoute.link}>{selectedRoute.link}</h1>
          {blockNote(selectedRoute) && (
            <div className="rp-block-note" role="status" data-testid="route-block-note">
              {blockNote(selectedRoute)}
            </div>
          )}
          {selectedRoute.domain?.name && (
            <div className="rd-line">
              <span className="rd-short" title={shortUrl(selectedRoute)} data-testid="route-short-url">
                {displayDest(shortUrl(selectedRoute))}
              </span>
              <CopyButton text={shortUrl(selectedRoute)} label="Copy short URL" />
              <a
                className="row-btn"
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
          <div className="rd-line">
            <span className="rd-arrow" aria-hidden="true">&rarr;</span>
            <span className="rd-dest" title={selectedRoute.dest} data-testid="route-destination">
              {selectedRoute.dest}
            </span>
            {selectedRoute.dest && (
              <>
                <CopyButton text={selectedRoute.dest} label="Copy destination" />
                <a
                  className="row-btn"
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
          <div className="rd-actions">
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

            <RangeGroup options={RANGES} value={timeRange} onChange={setTimeRange} />
            <RefreshButton
              onClick={() => fetchAnalytics(selectedRoute)}
              loading={analyticsLoading}
              label="Refresh analytics"
            />
          </div>
      </div>

      {analyticsPaused ? (
        <AnalyticsPausedPanel pause={analyticsPaused} />
      ) : analyticsLoading && !analytics ? (
        <LoadingSpinner message="Loading analytics..." />
      ) : analytics ? (
        <div
          className={analyticsLoading ? 'content-refreshing' : undefined}
          aria-busy={analyticsLoading}
          data-testid="route-analytics-body"
        >

          <FiguresChart
            row={[
              {
                metric: 'clicks',
                label: 'Clicks',
                value: (analytics.totalClicks ?? 0).toLocaleString(),
                testId: 'route-total-clicks',
              },
              {
                metric: 'sessions',
                label: 'Sessions',
                value: analytics.sessions.toLocaleString(),
                title: "A visitor's first click on this route within 30 minutes",
                testId: 'route-sessions',
              },
              {
                metric: 'visitors',
                label: 'Visitors',
                value: analytics.visitors.toLocaleString(),
                title: 'Distinct visitors (IP addresses), each counted once over the period',
                testId: 'route-visitors',
              },
              {
                metric: 'human',
                label: `Human${percentOf(analytics.humanClicks)}`,
                value: (analytics.humanClicks ?? 0).toLocaleString(),
              },
              {
                metric: 'bot',
                label: `Bot${percentOf(analytics.botClicks)}`,
                value: (analytics.botClicks ?? 0).toLocaleString(),
              },
            ]}
            rowExtra={<RouteConversionStat conversions={conversions} />}
            daily={analytics.daily}
            scope="for this route"
            metric={metric}
            onMetricChange={setMetric}
            mode={chartMode}
            onModeChange={setChartMode}
          />

          <RouteVariants route={selectedRoute} workspaceId={workspaceId} range={timeRange} refreshKey={refreshKey} />

          <div className="ledger-pair">
            <TrafficSources scope={insightScope} range={timeRange} refreshKey={refreshKey} />
            <TopCountries
              countries={analytics.topCountries}
              totalClicks={analytics.totalClicks}
              highlighted={highlightedCountry}
              onHighlight={setHighlightedCountry}
            />
          </div>

          {/* Either takes the row alone, or neither shows */}
          <div className="ledger-pair">
            <TopDestinations scope={insightScope} range={timeRange} refreshKey={refreshKey} onlyIfSeveral />
            <RouteConversions conversions={conversions} range={timeRange} />
          </div>

          <div className="ledger-pair">
            <DeviceBars desc="By device and system" devices={analytics.topDevices} />
            <BrowserBars browsers={analytics.topBrowsers} />
          </div>

          {timeRange !== '24h' && <ActivityHeatmap scope={insightScope} range={timeRange} refreshKey={refreshKey} />}

          <GeographicDistribution
            countries={analytics.topCountries}
            totalClicks={analytics.totalClicks}
            highlighted={highlightedCountry}
            onHighlight={setHighlightedCountry}
          />
        </div>
      ) : analyticsFailed ? (
          <LoadError
            title="Analytics could not be loaded"
            message="Something went wrong while loading this route's analytics."
            onRetry={() => fetchAnalytics(selectedRoute)}
          />
      ) : (
        <LoadingSpinner message="Loading analytics..." />
      )}
    </>
  );
};

export default RouteDetail;
