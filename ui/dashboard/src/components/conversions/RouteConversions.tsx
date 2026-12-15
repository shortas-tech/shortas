import React from 'react';
import { Link } from 'react-router-dom';
import { Target } from 'lucide-react';
import { ConversionSummaryItem } from '../../services/api';
import { formatChange, formatMoney, formatRate } from './analyticsFormat';
import { Loaded, routeConversionTotal } from './useConversions';
import './Conversions.css';

/**
 * Conversions driven by one route, per conversion, for route analytics. Shown
 * only when the route had conversions in the period; the total, or the setup
 * hint at zero, is among the key figures.
 */
const RouteConversions: React.FC<{ conversions: Loaded<ConversionSummaryItem[]>; range: string }> = ({
  conversions: { data: items, refreshing },
  range,
}) => {
  if (!items || routeConversionTotal(items) === 0) return null;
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
        className={refreshing ? 'content-refreshing' : undefined}
        aria-busy={refreshing}
        data-testid="route-conversions-body"
      >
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
      </div>
    </section>
  );
};

export default RouteConversions;
