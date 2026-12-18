import React from 'react';
import { Link } from 'react-router-dom';
import { BarChart3, ChevronLeft, ChevronRight, Columns, LayoutGrid, LayoutList, RefreshCw, Search, X } from 'lucide-react';
import { RouteDto, RouteSort } from '../../services/api';
import Dropdown from '../Dropdown';
import RefreshButton from '../RefreshButton';
import { SuspendedBadge } from '../plans/PlanHints';
import RouteActionsMenu, { RouteActionGroup } from './RouteActionsMenu';
import RouteIcon from './RouteIcon';
import { RouteClicks } from './useRoutesPage';
import {
  ClicksPeriod,
  ROUTES_PAGE_SIZE,
  RouteStatusFilter,
  RoutesQuery,
  blockNote,
  displayDest,
  effectiveStatus,
  statusBadgeClass,
  statusLabel,
} from './routeHelpers';

export const STATUS_OPTIONS: { value: RouteStatusFilter; label: string }[] = [
  { value: 'all', label: 'All statuses' },
  { value: 'active', label: 'Active' },
  { value: 'inactive', label: 'Inactive' },
  { value: 'blocked', label: 'Blocked' },
];

export const SORT_OPTIONS: { value: RouteSort; label: string }[] = [
  { value: 'created_desc', label: 'Newest' },
  { value: 'created_asc', label: 'Oldest' },
  { value: 'link_asc', label: 'Link A–Z' },
];

/** One card per row, or cards in as many columns as fit. */
export type RoutesLayout = 'list' | 'grid';

const LAYOUT_OPTIONS: { value: RoutesLayout; label: string; icon: React.ReactNode }[] = [
  { value: 'list', label: 'List', icon: <LayoutList size={16} /> },
  { value: 'grid', label: 'Grid', icon: <LayoutGrid size={16} /> },
];

const PERIOD_DAYS_LABEL: Record<ClicksPeriod, string> = { '7d': '7 days', '30d': '30 days', '90d': '90 days' };

const PERIOD_OPTIONS: { value: ClicksPeriod; label: string }[] = [
  { value: '7d', label: '7D' },
  { value: '30d', label: '30D' },
  { value: '90d', label: '90D' },
];

interface RoutesListProps {
  routes: RouteDto[];
  totalCount: number;
  loading: boolean;
  error: string | null;
  onRetry: () => void;
  query: RoutesQuery;
  onQueryChange: (change: Partial<RoutesQuery>) => void;
  period: ClicksPeriod;
  onPeriodChange: (period: ClicksPeriod) => void;
  /** Click counts, or null when clicks are not shown. */
  clicks: RouteClicks;
  iconRefreshKey: number;
  routeHref: (route: RouteDto) => string;
  onOpen: (route: RouteDto) => void;
  actionsFor: (route: RouteDto) => RouteActionGroup[];
  /** The New route button, or what stands in its place. */
  createControl: React.ReactNode;
  /** Plan hints shown under the toolbar. */
  notice?: React.ReactNode;
  layout: RoutesLayout;
  onLayoutChange: (layout: RoutesLayout) => void;
  /** Ids of the selected routes, on any page. */
  selectedIds: Set<string>;
  onToggleSelect: (route: RouteDto) => void;
  onClearSelection: () => void;
  /** Opens the comparison of the selected routes. */
  onCompare: () => void;
}

const ClicksCell: React.FC<{ clicks: RouteClicks; routeId?: string }> = ({ clicks, routeId }) => {
  if (clicks === 'loading') return <span className="rp-clicks-pending" aria-label="Loading clicks">…</span>;
  if (clicks === 'failed' || clicks === null) return <span title="Clicks could not be loaded">–</span>;
  return <>{(routeId ? clicks[routeId] ?? 0 : 0).toLocaleString()}</>;
};

/** Page numbers to offer around the current page, with null for a gap. */
export const pageWindow = (page: number, pages: number): (number | null)[] => {
  if (pages <= 7) return Array.from({ length: pages }, (_, i) => i + 1);
  const wanted = new Set([1, pages, page - 1, page, page + 1]);
  const out: (number | null)[] = [];
  let last = 0;
  for (let p = 1; p <= pages; p++) {
    if (!wanted.has(p)) continue;
    if (p - last > 1) out.push(null);
    out.push(p);
    last = p;
  }
  return out;
};

const Pagination: React.FC<{ page: number; totalCount: number; onPage: (page: number) => void }> = ({
  page,
  totalCount,
  onPage,
}) => {
  const pages = Math.max(1, Math.ceil(totalCount / ROUTES_PAGE_SIZE));
  const first = totalCount === 0 ? 0 : (page - 1) * ROUTES_PAGE_SIZE + 1;
  const last = Math.min(page * ROUTES_PAGE_SIZE, totalCount);
  return (
    <nav className="rp-pagination" aria-label="Pages">
      <span className="rp-range" data-testid="routes-range">
        {first}–{last} of {totalCount.toLocaleString()}
      </span>
      {pages > 1 && (
        <div className="rp-pages">
          <button
            type="button"
            className="rp-page-btn"
            aria-label="Previous page"
            disabled={page <= 1}
            onClick={() => onPage(page - 1)}
          >
            <ChevronLeft size={14} />
          </button>
          {pageWindow(page, pages).map((p, i) =>
            p === null ? (
              <span key={`gap-${i}`} className="rp-page-gap">…</span>
            ) : (
              <button
                key={p}
                type="button"
                className={`rp-page-btn${p === page ? ' active' : ''}`}
                aria-label={`Page ${p}`}
                aria-current={p === page ? 'page' : undefined}
                onClick={() => onPage(p)}
              >
                {p}
              </button>
            )
          )}
          <button
            type="button"
            className="rp-page-btn"
            aria-label="Next page"
            disabled={page >= pages}
            onClick={() => onPage(page + 1)}
          >
            <ChevronRight size={14} />
          </button>
        </div>
      )}
    </nav>
  );
};

const StatusBadges: React.FC<{ route: RouteDto }> = ({ route }) => (
  <>
    <span className={`badge ${statusBadgeClass(effectiveStatus(route))}`} title={blockNote(route) ?? undefined}>
      {statusLabel(effectiveStatus(route))}
    </span>
    {route.suspendedByPlan && (
      <SuspendedBadge title="Served as blocked: the Owner's plan allows fewer routes. Upgrade or swap to restore it." />
    )}
    {route.code > 0 && <span className="rp-code">{route.code}</span>}
  </>
);

/** How many routes are selected, with Clear and, from two routes, Compare. */
const SelectionBar: React.FC<{ count: number; onClear: () => void; onCompare: () => void }> = ({
  count,
  onClear,
  onCompare,
}) => (
  <div className="rp-selection-bar" role="group" aria-label="Selected routes">
    <span className="rp-selection-count" data-testid="routes-selected-count">
      {count.toLocaleString()} selected
    </span>
    <button type="button" className="btn btn-outline btn-sm" onClick={onClear}>
      <X size={14} />
      Clear
    </button>
    {count >= 2 && (
      <button type="button" className="btn btn-primary btn-sm" onClick={onCompare}>
        <Columns size={14} />
        Compare
      </button>
    )}
  </div>
);

const EmptyRoutes: React.FC<{ query: RoutesQuery }> = ({ query }) => (
  <div className="rs-empty-list">
    <div className="rs-empty-list-icon">
      <BarChart3 />
    </div>
    <h3 className="rs-empty-list-title">No routes found</h3>
    <p className="rs-empty-list-desc">
      {query.search || query.status !== 'all'
        ? 'Try adjusting your search or filters.'
        : 'Create your first route to get started.'}
    </p>
  </div>
);

/** The full-width list of a workspace's routes at /routes, as cards. */
const RoutesList: React.FC<RoutesListProps> = ({
  routes,
  totalCount,
  loading,
  error,
  onRetry,
  query,
  onQueryChange,
  period,
  onPeriodChange,
  clicks,
  iconRefreshKey,
  routeHref,
  onOpen,
  actionsFor,
  createControl,
  notice,
  layout,
  onLayoutChange,
  selectedIds,
  onToggleSelect,
  onClearSelection,
  onCompare,
}) => {
  const clicksShown = clicks !== null;
  const searching = loading && query.search.trim() !== '';

  return (
    <div className="rp-list">
      <div className="page-header">
        <div className="page-title-section">
          <h1 className="page-title">Routes</h1>
          <p className="page-subtitle">Manage your short links and see how they perform</p>
        </div>
        {createControl && <div className="page-actions">{createControl}</div>}
      </div>
      {notice}

      <div className="toolbar">
        <div className="toolbar-section">
          <Dropdown
            value={query.status}
            onChange={(v) => onQueryChange({ status: v as RouteStatusFilter })}
            options={STATUS_OPTIONS}
          />
          <Dropdown
            value={query.sort}
            onChange={(v) => onQueryChange({ sort: v as RouteSort })}
            options={SORT_OPTIONS}
          />
          {clicksShown && (
            <div className="range-group" role="group" aria-label="Clicks period">
              {PERIOD_OPTIONS.map((o) => (
                <button
                  key={o.value}
                  type="button"
                  className={`range-btn ${period === o.value ? 'active' : ''}`}
                  aria-pressed={period === o.value}
                  onClick={() => onPeriodChange(o.value)}
                >
                  {o.label}
                </button>
              ))}
            </div>
          )}
          <RefreshButton onClick={onRetry} loading={loading} label="Refresh routes" />
        </div>
        <div className="toolbar-section">
          <div className="range-group" role="group" aria-label="Layout">
            {LAYOUT_OPTIONS.map((o) => (
              <button
                key={o.value}
                type="button"
                className={`range-btn rp-layout-btn ${layout === o.value ? 'active' : ''}`}
                aria-pressed={layout === o.value}
                aria-label={o.label}
                title={o.label}
                onClick={() => onLayoutChange(o.value)}
              >
                {o.icon}
              </button>
            ))}
          </div>
          <div className="search-box rp-search-box">
            {searching ? <RefreshCw size={16} className="icon-spin" /> : <Search size={16} />}
            <input
              type="text"
              placeholder="Search links and destinations..."
              aria-label="Search routes"
              value={query.search}
              onChange={(e) => onQueryChange({ search: e.target.value })}
            />
          </div>
        </div>
      </div>

      {error ? (
        <div className="alert alert-error rp-error">
          <p>{error}</p>
          <button className="btn btn-primary btn-sm" onClick={onRetry}>Retry</button>
        </div>
      ) : (
        <div className={`rp-cards-view${loading ? ' content-refreshing' : ''}`} aria-busy={loading}>
          <div className="rp-cards-header">
            <h3 className="chart-title">
              All routes
              <span className="badge badge-secondary" data-testid="routes-count">{totalCount.toLocaleString()}</span>
            </h3>
            {selectedIds.size > 0 ? (
              <SelectionBar count={selectedIds.size} onClear={onClearSelection} onCompare={onCompare} />
            ) : (
              clicksShown && <div className="rp-card-meta">Clicks over the last {PERIOD_DAYS_LABEL[period]}</div>
            )}
          </div>
          <ul className={`rp-cards${layout === 'grid' ? ' rp-cards-grid' : ''}`} aria-label="Routes">
            {routes.map((route) => {
              const selected = !!route.id && selectedIds.has(route.id);
              return (
              <li
                key={route.id || route.link}
                className={`card rp-route-card${selected ? ' selected' : ''}`}
                onClick={() => onOpen(route)}
              >
                {/* The label widens the tap zone around the box; clicks in it
                    toggle the checkbox and never reach the card. */}
                <label className="rp-route-card-select" onClick={(e) => e.stopPropagation()}>
                  <input
                    type="checkbox"
                    className="check"
                    aria-label={`Select ${route.link}`}
                    checked={selected}
                    disabled={!route.id}
                    onChange={() => onToggleSelect(route)}
                  />
                </label>
                <RouteIcon route={route} iconRefreshKey={iconRefreshKey} />
                <div className="rp-route-card-details">
                  <div className="rp-route-card-name">
                    <Link
                      to={routeHref(route)}
                      className="rp-link rp-route-card-link"
                      title={route.link}
                      onClick={(e) => e.stopPropagation()}
                    >
                      {route.link}
                    </Link>
                    <StatusBadges route={route} />
                  </div>
                  <div className="rp-route-card-meta">
                    {route.domain?.name && (
                      <span className="rp-route-card-short" title={`${route.domain.name}/${route.link}`}>
                        {route.domain.name}/{route.link}
                      </span>
                    )}
                    <span className="rp-route-card-dest" title={route.dest}>
                      <span aria-hidden="true">&rarr; </span>
                      {displayDest(route.dest)}
                    </span>
                  </div>
                  {blockNote(route) && (
                    <div className="rp-block-note" data-testid="route-block-note">{blockNote(route)}</div>
                  )}
                </div>
                {clicksShown && (
                  <div className="rp-route-card-clicks">
                    <span className="rp-route-card-clicks-value"><ClicksCell clicks={clicks} routeId={route.id} /></span>
                    <span className="rp-route-card-clicks-label">clicks</span>
                  </div>
                )}
                <div className="rp-route-card-actions">
                  <RouteActionsMenu routeLabel={route.link} groups={actionsFor(route)} />
                </div>
              </li>
              );
            })}
          </ul>
          {!loading && routes.length === 0 && <EmptyRoutes query={query} />}
          <div className="card rp-cards-footer">
            <Pagination page={query.page} totalCount={totalCount} onPage={(page) => onQueryChange({ page })} />
          </div>
        </div>
      )}
    </div>
  );
};

export default RoutesList;
