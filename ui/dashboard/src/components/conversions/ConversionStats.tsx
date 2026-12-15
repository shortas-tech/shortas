import React from 'react';
import { Link } from 'react-router-dom';
import { Coins, Target } from 'lucide-react';
import { ConversionSummaryItem, WorkspaceConversionSummary } from '../../services/api';
import { formatChange, formatMoney } from './analyticsFormat';
import { Loaded, routeConversionTotal } from './useConversions';
import './Conversions.css';

const Tile: React.FC<{
  icon: React.ReactNode;
  value: React.ReactNode;
  label: string;
  testId: string;
  children?: React.ReactNode;
}> = ({ icon, value, label, testId, children }) => (
  <div className="stats-card">
    <div className="stats-icon warning">{icon}</div>
    <div className="stats-content">
      <div className="stats-value" data-testid={testId}>{value}</div>
      <div className="stats-label">{label}</div>
      {children}
    </div>
  </div>
);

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
    return <Tile icon={<Target />} value="—" label="Conversions unavailable" testId="dashboard-conversions" />;
  }
  if (!data || data.items.length === 0) return null;
  const change = formatChange(data.current.conversions, data.previous.conversions || null, periodLabel);
  return (
    <>
      <Tile
        icon={<Target />}
        value={data.current.conversions.toLocaleString()}
        label="Conversions"
        testId="dashboard-conversions"
      >
        <div className={`stats-change ${change.mod}`}>{change.text}</div>
      </Tile>
      {Object.entries(data.current.revenue).map(([currency, value]) => (
        <Tile
          key={currency}
          icon={<Coins />}
          value={formatMoney(value, currency)}
          label={`Net revenue (${currency})`}
          testId={`dashboard-revenue-${currency}`}
        />
      ))}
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
    return <Tile icon={<Target />} value="—" label="Conversions unavailable" testId="route-conversions-total" />;
  }
  if (!data || data.length === 0) return null;
  const total = routeConversionTotal(data);
  const setup = data.length === 1 ? `/conversions/${data[0].conversion.id}/install` : '/conversions';
  return (
    <Tile icon={<Target />} value={total.toLocaleString()} label="Conversions" testId="route-conversions-total">
      {total === 0 ? (
        <Link className="stats-change neutral" to={setup}>No conversions in this period · Check setup</Link>
      ) : (
        <div className="stats-change neutral">{data.map((i) => i.conversion.name).join(', ')}</div>
      )}
    </Tile>
  );
};
