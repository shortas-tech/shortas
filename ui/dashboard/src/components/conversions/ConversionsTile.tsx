import React from 'react';
import { Link } from 'react-router-dom';
import { Target } from 'lucide-react';
import { WorkspaceConversionSummary } from '../../services/api';
import { formatRate } from './analyticsFormat';
import { Loaded } from './useConversions';
import './Conversions.css';

/**
 * The workspace's top conversions, for the main dashboard. Shown only when
 * the period had conversions; the totals are among the key figures.
 */
const ConversionsTile: React.FC<{ conversions: Loaded<WorkspaceConversionSummary> }> = ({
  conversions: { data, refreshing },
}) => {
  if (!data || data.current.conversions === 0) return null;
  const top = [...data.items]
    .filter((i) => i.summary.current.conversions > 0)
    .sort((a, b) => b.summary.current.conversions - a.summary.current.conversions)
    .slice(0, 5);
  return (
    <section className="chart-card" aria-label="Conversions">
      <div className="chart-header">
        <h3 className="chart-title">
          <Target size={16} />
          Conversions
        </h3>
        <p className="chart-desc">
          Top conversions in this workspace. <Link to="/conversions">All conversions</Link>
        </p>
      </div>
      <ul className={`db-conversions-list${refreshing ? ' content-refreshing' : ''}`} aria-busy={refreshing}>
        {top.map(({ conversion, summary }) => (
          <li key={conversion.id}>
            <Link to={`/conversions/${conversion.id}`}>{conversion.name}</Link>
            <span>
              {summary.current.conversions.toLocaleString()}
              <span className="cva-muted"> · {formatRate(summary.current.rate)}</span>
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
};

export default ConversionsTile;
