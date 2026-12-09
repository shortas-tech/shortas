import React, { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { Target } from 'lucide-react';
import { apiService, ConversionSummaryItem } from '../../services/api';
import { formatChange, formatMoney, formatRate, periodDates } from './analyticsFormat';
import './Conversions.css';

/** The route page's ranges, as whole UTC days like the statistics API counts them. */
const RANGE_DAYS: Record<string, number> = { '24h': 1, '7d': 7, '30d': 30, '90d': 90 };

interface Props {
  workspaceId: string;
  routeId: string;
  /** The route page's range: 24h, 7d, 30d or 90d. */
  range: string;
  canManage: boolean;
}

/** Conversions driven by one route, per conversion, for route analytics. */
const RouteConversions: React.FC<Props> = ({ workspaceId, routeId, range, canManage }) => {
  const [items, setItems] = useState<ConversionSummaryItem[] | null>(null);
  const [failed, setFailed] = useState(false);
  // While another route or range loads, the previous figures stay, dimmed,
  // so the section keeps its height.
  const [refreshing, setRefreshing] = useState(false);

  useEffect(() => {
    let current = true;
    setRefreshing(true);
    apiService.conversions
      .routeSummary(workspaceId, routeId, periodDates(RANGE_DAYS[range] ?? 7))
      .then((d) => {
        if (!current) return;
        setItems(d);
        setFailed(false);
      })
      .catch(() => {
        if (!current) return;
        setItems(null);
        setFailed(true);
      })
      .finally(() => current && setRefreshing(false));
    return () => {
      current = false;
    };
  }, [workspaceId, routeId, range]);

  let body: React.ReactNode;
  if (failed) {
    body = <div className="cva-empty">Conversions are unavailable right now.</div>;
  } else if (!items) {
    body = <div className="cva-empty">Loading…</div>;
  } else if (items.length === 0) {
    body = (
      <div className="empty-state">
        <div className="empty-state-title">Not tracked</div>
        <div className="empty-state-description">No active conversion covers this route.</div>
        <Link className="btn btn-sm btn-primary" to={canManage ? '/conversions/new' : '/conversions'}>
          {canManage ? 'Create a conversion' : 'View conversions'}
        </Link>
      </div>
    );
  } else if (items.every((i) => i.summary.current.conversions === 0)) {
    // Covered but nothing arrived: most often the site's script or server call is missing.
    const setup = items.length === 1 ? `/conversions/${items[0].conversion.id}/install` : '/conversions';
    body = (
      <div className="empty-state">
        <div className="empty-state-title">No conversions in this period</div>
        <div className="empty-state-description">
          Tracked by {items.map((i) => i.conversion.name).join(', ')}. Check that the site sends its events.
        </div>
        <Link className="btn btn-sm btn-secondary" to={setup}>Check setup</Link>
      </div>
    );
  } else {
    body = (
      <ul className="rc-list">
        {items.map(({ conversion, summary }) => {
          const { current, previous } = summary;
          const change = formatChange(current.conversions, previous.conversions || null, range);
          const revenue = current.currencies.filter((c) => Number(c.netRevenue) !== 0);
          return (
            <li key={conversion.id}>
              <Link className="cv-name" to={`/conversions/${conversion.id}/analytics`}>{conversion.name}</Link>
              <div className="rc-figures">
                <span><strong>{current.conversions.toLocaleString()}</strong> conversions</span>
                <span className={`stats-change ${change.mod}`}>{change.text}</span>
                <span>{formatRate(current.rate)} rate</span>
                {revenue.map((c) => (
                  <span key={c.currency}>{formatMoney(c.netRevenue, c.currency)} net</span>
                ))}
              </div>
            </li>
          );
        })}
      </ul>
    );
  }

  return (
    <section className="chart-card" aria-label="Conversions">
      <div className="chart-header">
        <h3 className="chart-title">
          <Target size={16} />
          Conversions
        </h3>
        <p className="chart-desc">Conversions driven by this route. Rates use the click's date, totals the event's.</p>
      </div>
      <div
        className={refreshing && (items || failed) ? 'content-refreshing' : undefined}
        aria-busy={refreshing}
        data-testid="route-conversions-body"
      >
        {body}
      </div>
    </section>
  );
};

export default RouteConversions;
