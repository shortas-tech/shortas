import React from 'react';
import { Link } from 'react-router-dom';
import { ChevronLeft } from 'lucide-react';
import { RouteDto } from '../../services/api';
import RouteIcon from './RouteIcon';
import { effectiveStatus, statusBadgeClass, statusLabel } from './routeHelpers';

interface RoutesRailProps {
  routes: RouteDto[];
  currentId: string | null;
  routeHref: (route: RouteDto) => string;
  onBack: () => void;
  /** Dimmed and unresponsive while a form or the QR designer is shown. */
  inert: boolean;
  iconRefreshKey: number;
}

/** The narrow list of the compared routes beside their detail views: the
 * list's rows without the destination or clicks. Below 900px it is a strip
 * above the detail. */
const RoutesRail: React.FC<RoutesRailProps> = ({
  routes,
  currentId,
  routeHref,
  onBack,
  inert,
  iconRefreshKey,
}) => (
  <aside
    className={`rp-rail${inert ? ' inert' : ''}`}
    aria-label="Compared routes"
    aria-disabled={inert || undefined}
    data-testid="routes-rail"
  >
    <div className="rp-rail-head">
      <button type="button" className="rp-rail-back" onClick={onBack} tabIndex={inert ? -1 : undefined}>
        <ChevronLeft size={14} />
        All routes
      </button>
      <span className="rp-rail-title">Comparing {routes.length}</span>
    </div>
    <nav className="rp-rail-list" aria-label="Compared routes">
      {routes.map((route) => {
        const current = route.id === currentId;
        return (
          <Link
            key={route.id || route.link}
            to={routeHref(route)}
            className={`rp-rail-item${current ? ' current' : ''}`}
            aria-current={current ? 'page' : undefined}
            title={route.domain?.name ? `${route.domain.name}/${route.link}` : route.link}
            tabIndex={inert ? -1 : undefined}
            onClick={(e) => {
              if (inert) e.preventDefault();
            }}
          >
            <RouteIcon route={route} iconRefreshKey={iconRefreshKey} />
            <span className="rp-rail-item-details">
              <span className="rp-rail-item-name">
                <span className="rp-rail-link">{route.link}</span>
                <span className={`badge ${statusBadgeClass(effectiveStatus(route))}`}>{statusLabel(effectiveStatus(route))}</span>
              </span>
              {route.domain?.name && (
                <span className="rp-rail-item-short">{route.domain.name}/{route.link}</span>
              )}
            </span>
          </Link>
        );
      })}
    </nav>
  </aside>
);

export default RoutesRail;
