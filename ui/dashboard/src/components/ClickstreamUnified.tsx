import React, { useState, useEffect, useRef, useCallback } from 'react';
import { Bot, Pause, Play, Search, X } from 'lucide-react';
import { apiService, ClickStreamEvent, ClickStreamStats } from '../services/api';
import { useWorkspace } from '../contexts/WorkspaceContext';
import Dropdown from './Dropdown';
import LoadingSpinner from './LoadingSpinner';
import RefreshButton from './RefreshButton';
import { useAnalyticsPaused } from '../hooks/useAnalyticsPaused';
import { AnalyticsPausedPanel } from './plans/PlanHints';
import { browserIcon, deviceTypeIcon, osIcon } from './UserAgentIcons';
import { classifyDeviceType, DEVICE_TYPE_LABELS, DeviceType, deviceModelLabel } from '../utils/deviceType';
import { placeLabel } from '../utils/countries';
import { routeAddress } from '../utils/routeAddress';
import Address from './Address';
import LedgerSection, { LoadError } from './LedgerSection';
import RangeGroup from './RangeGroup';
import './DesignSystem.css';
import './Clickstream.css';

interface ClickEvent {
  id: string;
  timestamp: string;
  url: string;
  routeName: string;
  routeDomainName: string;
  /** The country's code, or "Unknown". */
  country: string;
  /** The country and city as shown. */
  place: string;
  deviceType: DeviceType;
  deviceModel: string | null;
  browser: string;
  osFamily: string;
  os: string;
  ip: string;
  userType: 'new' | 'returning';
  isBot: boolean;
}

interface ClickstreamFilters {
  device: string;
  country: string;
  route: string;
  search: string;
}

const DATE_RANGES = [
  { value: '1h', label: '1H' },
  { value: '24h', label: '24H' },
  { value: '7d', label: '7D' },
  { value: '30d', label: '30D' },
];

const Clickstream: React.FC = () => {
  const { currentWorkspaceId, loading: workspacesLoading, refreshWorkspaces } = useWorkspace();
  const [events, setEvents] = useState<ClickEvent[]>([]);
  const [filteredEvents, setFilteredEvents] = useState<ClickEvent[]>([]);
  const [loading, setLoading] = useState(true);
  // Once data is on screen, a reload keeps it there (dimmed) instead of
  // swapping the page for the full-page spinner.
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [isLive, setIsLive] = useState(true);
  const analyticsPaused = useAnalyticsPaused();
  // Polling would only be refused while analytics are paused.
  useEffect(() => {
    if (analyticsPaused) setIsLive(false);
  }, [analyticsPaused]);
  const [filters, setFilters] = useState<ClickstreamFilters>({
    device: 'all',
    country: 'all',
    route: 'all',
    search: ''
  });
  const [stats, setStats] = useState({
    totalClicks: 0,
    uniqueClicks: 0,
    botClicks: 0
  });
  const [dateRange, setDateRange] = useState('24h');

  const intervalRef = useRef<NodeJS.Timeout | null>(null);

  const mapToClickEvent = (apiEvent: ClickStreamEvent): ClickEvent => {
    return {
      id: apiEvent.id,
      timestamp: apiEvent.created,
      url: apiEvent.dest || '',
      routeName: apiEvent.route_name || '',
      routeDomainName: apiEvent.route_domain_name || '',
      country: apiEvent.country || 'Unknown',
      place: placeLabel(apiEvent.country, apiEvent.location?.split(',')[0]),
      deviceType: classifyDeviceType({
        os: apiEvent.os_family,
        browser: apiEvent.user_agent_family,
        device: apiEvent.device_family,
        isBot: apiEvent.is_bot,
      }),
      deviceModel: deviceModelLabel(apiEvent.device_family),
      browser: apiEvent.user_agent_family || 'Unknown',
      osFamily: apiEvent.os_family || '',
      os: `${apiEvent.os_family || 'Unknown'} ${apiEvent.os_version || ''}`.trim(),
      ip: apiEvent.ip || 'Unknown',
      userType: apiEvent.is_unique ? 'new' : 'returning',
      isBot: apiEvent.is_bot
    };
  };

  const updateStats = (raw: ClickStreamStats | null) => {
    if (!raw) return;
    setStats({
      totalClicks: raw.total_clicks ?? 0,
      uniqueClicks: raw.unique_clicks ?? 0,
      botClicks: raw.bot_clicks ?? 0,
    });
  };

  const getDateRange = useCallback(() => {
    const endDate = new Date();
    const startDate = new Date();

    switch (dateRange) {
      case '1h':
        startDate.setHours(startDate.getHours() - 1);
        break;
      case '24h':
        startDate.setHours(startDate.getHours() - 24);
        break;
      case '7d':
        startDate.setDate(startDate.getDate() - 7);
        break;
      case '30d':
        startDate.setDate(startDate.getDate() - 30);
        break;
    }

    return {
      startDate: startDate.toISOString(),
      endDate: endDate.toISOString()
    };
  }, [dateRange]);

  const fetchInitialData = useCallback(async () => {
    // Clicks are always those of one workspace.
    if (!currentWorkspaceId) return;
    try {
      setLoading(true);
      setError(null);

      const { startDate, endDate } = getDateRange();
      const params = {
        from: startDate,
        to: endDate,
      };
      // The totals count whole days.
      const days = { ...params, from: startDate.slice(0, 10), to: endDate.slice(0, 10) };

      const [rawEvents, rawStats] = await Promise.all([
        apiService.clickstream.getAll(currentWorkspaceId, params).catch(() => null),
        apiService.clickstream.getStats(currentWorkspaceId, days).catch(() => null)
      ]);

      const eventList = Array.isArray(rawEvents)
        ? rawEvents
        : Array.isArray((rawEvents as any)?.data)
          ? (rawEvents as any).data
          : [];

      setEvents(eventList.map(mapToClickEvent));
      updateStats(rawStats);
      setLoaded(true);
    } catch (err) {
      setError('Failed to load clickstream data');
      console.error('Error fetching clickstream data:', err);
    } finally {
      setLoading(false);
    }
  }, [getDateRange, currentWorkspaceId]);

  const refreshData = useCallback(async () => {
    if (!isLive || !currentWorkspaceId) return;

    try {
      const { startDate, endDate } = getDateRange();
      const params = {
        from: startDate,
        to: endDate,
      };
      // The totals count whole days.
      const days = { ...params, from: startDate.slice(0, 10), to: endDate.slice(0, 10) };

      const [rawEvents, rawStats] = await Promise.all([
        apiService.clickstream.getAll(currentWorkspaceId, params).catch(() => null),
        apiService.clickstream.getStats(currentWorkspaceId, days).catch(() => null)
      ]);

      const eventList = Array.isArray(rawEvents)
        ? rawEvents
        : Array.isArray((rawEvents as any)?.data)
          ? (rawEvents as any).data
          : [];

      setEvents(eventList.map(mapToClickEvent));
      updateStats(rawStats);
    } catch (err) {
      console.error('Error refreshing clickstream data:', err);
    }
  }, [isLive, getDateRange, currentWorkspaceId]);

  const applyFilters = useCallback(() => {
    let filtered = events;

    if (filters.device !== 'all') {
      filtered = filtered.filter(e => e.deviceType === filters.device);
    }

    if (filters.country !== 'all') {
      filtered = filtered.filter(e => e.country.toLowerCase().includes(filters.country.toLowerCase()));
    }

    if (filters.route !== 'all') {
      const routeFilter = filters.route.toLowerCase();
      filtered = filtered.filter(e =>
        e.routeName.toLowerCase().includes(routeFilter) ||
        e.routeDomainName.toLowerCase().includes(routeFilter)
      );
    }

    if (filters.search) {
      filtered = filtered.filter(e =>
        e.url.toLowerCase().includes(filters.search.toLowerCase()) ||
        routeAddress(e.routeDomainName, e.routeName).full.toLowerCase().includes(filters.search.toLowerCase()) ||
        e.place.toLowerCase().includes(filters.search.toLowerCase()) ||
        e.country.toLowerCase().includes(filters.search.toLowerCase())
      );
    }

    setFilteredEvents(filtered);
  }, [events, filters]);

  const startLiveUpdates = useCallback(() => {
    if (intervalRef.current) {
      clearInterval(intervalRef.current);
    }

    intervalRef.current = setInterval(() => {
      if (isLive) {
        refreshData();
      }
    }, 5000);
  }, [isLive, refreshData]);

  const stopLiveUpdates = () => {
    if (intervalRef.current) {
      clearInterval(intervalRef.current);
      intervalRef.current = null;
    }
  };

  const formatTimestamp = (timestamp: string) => {
    const date = new Date(timestamp);
    const now = new Date();
    const diff = now.getTime() - date.getTime();
    const seconds = Math.floor(diff / 1000);
    const minutes = Math.floor(seconds / 60);
    const hours = Math.floor(minutes / 60);

    if (seconds < 60) return `${seconds}s ago`;
    if (minutes < 60) return `${minutes}m ago`;
    if (hours < 24) return `${hours}h ago`;
    return date.toLocaleString();
  };

  const clearFilters = () => {
    setFilters({
      device: 'all',
      country: 'all',
      route: 'all',
      search: ''
    });
  };

  const hasActiveFilters = filters.device !== 'all' || filters.route !== 'all' || filters.search !== '';

  useEffect(() => {
    fetchInitialData();
    return () => { stopLiveUpdates(); };
  }, [fetchInitialData]);

  useEffect(() => {
    applyFilters();
  }, [applyFilters]);

  useEffect(() => {
    if (isLive) {
      startLiveUpdates();
    } else {
      stopLiveUpdates();
    }
    return () => stopLiveUpdates();
  }, [isLive, startLiveUpdates]);

  const title = (
    <div className="page-title-section">
      <h1 className="page-title">Clickstream</h1>
      <p className="page-subtitle">Real-time monitoring of link clicks and visitor activity</p>
    </div>
  );

  if (analyticsPaused) {
    return (
      <div className="container">
        <div className="page-header">{title}</div>
        <AnalyticsPausedPanel pause={analyticsPaused} />
      </div>
    );
  }

  if (!currentWorkspaceId && workspacesLoading === false) {
    return (
      <div className="container">
        <LoadError title="Error Loading Clickstream" message="Your workspaces could not be loaded." onRetry={refreshWorkspaces} />
      </div>
    );
  }

  if (loading && !loaded) {
    return <div className="container"><LoadingSpinner message="Loading clickstream..." /></div>;
  }

  if (error) {
    return (
      <div className="container">
        <LoadError title="Error Loading Clickstream" message={error} onRetry={fetchInitialData} />
      </div>
    );
  }

  const figures: [string, number][] = [
    ['Total Clicks', stats.totalClicks],
    ['Sessions', stats.uniqueClicks],
    ['Bot Clicks', stats.botClicks],
    ['Showing', filteredEvents.length],
  ];

  return (
    <div className="container">
      <div className="page-header">
        {title}
        <div className="page-actions">
          <span className={`status-label ${isLive ? 'good' : ''}`} role="status">
            <span className="cs-live-dot" aria-hidden="true" />
            {isLive ? 'Live' : 'Paused'}
          </span>
          <button
            type="button"
            className={`btn ${isLive ? 'btn-outline' : 'btn-primary'}`}
            onClick={() => setIsLive(!isLive)}
          >
            {isLive ? <Pause size={14} aria-hidden="true" /> : <Play size={14} aria-hidden="true" />}
            {isLive ? 'Pause' : 'Resume'}
          </button>
        </div>
      </div>

      <div className="toolbar">
        <div className="toolbar-section">
          <RangeGroup options={DATE_RANGES} value={dateRange} onChange={setDateRange} />
          <RefreshButton onClick={fetchInitialData} loading={loading} label="Refresh clickstream" />
          <Dropdown
            label="Device"
            value={filters.device}
            onChange={(v) => setFilters(prev => ({ ...prev, device: v }))}
            options={[
              { value: 'all', label: 'All Devices' },
              { value: 'desktop', label: 'Desktop' },
              { value: 'mobile', label: 'Mobile' },
              { value: 'tablet', label: 'Tablet' },
              { value: 'bot', label: 'Bot' },
            ]}
          />
        </div>

        <div className="toolbar-section">
          <div className="search-box list-search cs-search">
            <Search size={16} aria-hidden="true" />
            <input
              type="text"
              placeholder="Search routes, URLs, locations..."
              aria-label="Search routes, URLs, locations"
              value={filters.search}
              onChange={(e) => setFilters(prev => ({ ...prev, search: e.target.value }))}
            />
            {filters.search && (
              <button
                type="button"
                className="cs-clear-btn"
                aria-label="Clear search"
                onClick={() => setFilters(prev => ({ ...prev, search: '' }))}
              >
                <X size={14} aria-hidden="true" />
              </button>
            )}
          </div>
          {hasActiveFilters && (
            <button type="button" className="btn btn-outline" onClick={clearFilters}>
              Clear Filters
            </button>
          )}
        </div>
      </div>

      <div className={loading ? 'content-refreshing' : undefined} aria-busy={loading}>
        <div className="figures cs-figures">
          <div className="figures-row">
            {figures.map(([label, value]) => (
              <div key={label} className="figure">
                <span className="figure-label">{label}</span>
                <span className="figure-value">{value.toLocaleString()}</span>
              </div>
            ))}
          </div>
        </div>

        <LedgerSection
          title="Click Events"
          summary={isLive ? 'Auto-refreshing every 5s' : 'Updates paused'}
        >
          {filteredEvents.length > 0 ? (
            <table className="ledger-table cs-table" role="table">
              <thead>
                <tr role="row">
                  <th role="columnheader" className="cs-time">Time</th>
                  <th role="columnheader" className="cs-route">Route and destination</th>
                  <th role="columnheader">Place and IP address</th>
                  <th role="columnheader">Device</th>
                  <th role="columnheader">Browser and system</th>
                  <th role="columnheader" className="cs-type">Type</th>
                </tr>
              </thead>
              <tbody>
                {filteredEvents.map((event) => {
                  const DeviceIcon = deviceTypeIcon(event.deviceType);
                  const BrowserIcon = browserIcon(event.browser);
                  const OsIcon = osIcon(event.osFamily);
                  return (
                    <tr key={event.id} role="row" className={event.isBot ? 'cs-bot' : undefined}>
                      <td role="cell" className="cs-time">{formatTimestamp(event.timestamp)}</td>
                      <td role="cell" className="cs-route">
                        <Address address={routeAddress(event.routeDomainName, event.routeName)} />
                        <div className="address">→ {event.url || '—'}</div>
                      </td>
                      <td role="cell" className="cs-place">
                        <div>{event.place}</div>
                        <div className="address">{event.ip}</div>
                      </td>
                      <td role="cell" data-testid="cs-device-cell">
                        <div className="cs-line"><DeviceIcon size={14} />{DEVICE_TYPE_LABELS[event.deviceType]}</div>
                        {event.deviceModel && <div className="cs-sub">{event.deviceModel}</div>}
                      </td>
                      <td role="cell" data-testid="cs-ua-cell">
                        <div className="cs-line"><BrowserIcon size={14} />{event.browser}</div>
                        <div className="cs-line cs-sub"><OsIcon size={14} />{event.os}</div>
                      </td>
                      <td role="cell" className="cs-type">
                        <div className="cs-types">
                          <span className="status-label">{event.userType === 'new' ? 'New' : 'Returning'}</span>
                          {event.isBot && (
                            <span className="status-label wait"><Bot size={12} aria-hidden="true" />Bot</span>
                          )}
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          ) : (
            <div className="ledger-empty">
              <h4 className="ledger-title">No events found</h4>
              {hasActiveFilters
                ? 'No events match your current filters. Try adjusting your search criteria.'
                : 'No click events have been recorded in this time period.'}
            </div>
          )}
        </LedgerSection>
      </div>
    </div>
  );
};

export default Clickstream;
