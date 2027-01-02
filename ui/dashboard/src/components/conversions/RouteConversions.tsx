import React from 'react';
import { Link } from 'react-router-dom';
import { ConversionSummaryItem } from '../../services/api';
import LedgerSection from '../LedgerSection';
import Change from '../analytics/Change';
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
    <LedgerSection
      title="Conversions"
      summary="Conversions driven by this route. Rates use the click's date, totals the event's."
      label="Conversions"
    >
      <div
        className={refreshing ? 'content-refreshing' : undefined}
        aria-busy={refreshing}
        data-testid="route-conversions-body"
      >
        <ul className="ledger-rows compact">
          {items.map(({ conversion, summary }) => {
            const { current, previous } = summary;
            const change = formatChange(current.conversions, previous.conversions || null, range);
            const revenue = current.currencies.filter((c) => Number(c.net_revenue) !== 0);
            return (
              <li key={conversion.id} className="ledger-row rc-row">
                <Link className="ledger-name" to={`/conversions/${conversion.id}/analytics`}>{conversion.name}</Link>
                <div className="rc-figures">
                  <span><strong>{current.conversions.toLocaleString()}</strong> conversions</span>
                  <Change {...change} />
                  <span>{formatRate(current.rate)} rate</span>
                  {revenue.map((c) => (
                    <span key={c.currency} className="revenue">{formatMoney(c.net_revenue, c.currency)} net</span>
                  ))}
                </div>
              </li>
            );
          })}
        </ul>
      </div>
    </LedgerSection>
  );
};

export default RouteConversions;
