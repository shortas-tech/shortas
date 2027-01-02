import React from 'react';
import { Link } from 'react-router-dom';
import { Target } from 'lucide-react';
import { ConversionSummaryItem, WorkspaceConversionSummary } from '../../services/api';
import Change from '../analytics/Change';
import { Figure } from '../analytics/FiguresChart';
import { formatChange, formatMoney } from './analyticsFormat';
import { Loaded, routeConversionTotal } from './useConversions';
import './Conversions.css';

/**
 * The Dashboard's conversion key figures: conversions and net revenue per
 * currency, once the workspace has conversions. Nothing while loading or
 * when it has none; see `ConversionsOffer` for that case.
 */
export const WorkspaceConversionStats: React.FC<{
  conversions: Loaded<WorkspaceConversionSummary>;
  periodLabel: string;
}> = ({ conversions: { data, failed }, periodLabel }) => {
  if (failed) {
    return <Figure value="—" label="Conversions unavailable" testId="dashboard-conversions" />;
  }
  if (!data || data.items.length === 0) return null;
  const change = formatChange(data.current.conversions, data.previous.conversions || null, periodLabel);
  return (
    <>
      {Object.entries(data.current.revenue).map(([currency, value]) => (
        <Figure
          key={currency}
          value={formatMoney(value, currency)}
          label={`Net revenue (${currency})`}
          testId={`dashboard-revenue-${currency}`}
          kind="revenue"
        />
      ))}
      <Figure
        value={data.current.conversions.toLocaleString()}
        label="Conversions"
        testId="dashboard-conversions"
      >
        <Change {...change} />
      </Figure>
    </>
  );
};

/** One line inviting members who can manage conversions to create the first. */
export const ConversionsOffer: React.FC<{
  conversions: Loaded<WorkspaceConversionSummary>;
  canManage: boolean;
}> = ({ conversions: { data }, canManage }) =>
  canManage && data && data.items.length === 0 ? (
    <p className="db-conversions-offer">
      <Target size={14} aria-hidden="true" />
      See which links lead to sign-ups and sales. <Link to="/conversions/new">Create a conversion</Link>
    </p>
  ) : null;

/**
 * A route's conversions key figure, when an active conversion covers it. At
 * zero it links to the setup, which is most often what's missing.
 */
export const RouteConversionStat: React.FC<{ conversions: Loaded<ConversionSummaryItem[]> }> = ({
  conversions: { data, failed },
}) => {
  if (failed) {
    return <Figure value="—" label="Conversions unavailable" testId="route-conversions-total" />;
  }
  if (!data || data.length === 0) return null;
  const total = routeConversionTotal(data);
  const setup = data.length === 1 ? `/conversions/${data[0].conversion.id}/install` : '/conversions';
  return (
    <Figure value={total.toLocaleString()} label="Conversions" testId="route-conversions-total">
      {total === 0 ? (
        <Link className="figure-note" to={setup}>No conversions in this period · Check setup</Link>
      ) : (
        <span className="figure-note">{data.map((i) => i.conversion.name).join(', ')}</span>
      )}
    </Figure>
  );
};
