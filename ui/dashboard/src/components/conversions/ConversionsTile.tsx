import React from 'react';
import { Link } from 'react-router-dom';
import { WorkspaceConversionSummary } from '../../services/api';
import LedgerSection from '../LedgerSection';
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
    <LedgerSection
      title="Conversions"
      summary="Top conversions in this workspace"
      label="Conversions"
      controls={<Link to="/conversions">All conversions</Link>}
      busy={refreshing}
    >
      <ul className="ledger-rows compact">
        {top.map(({ conversion, summary }) => (
          <li key={conversion.id} className="ledger-row">
            <Link className="ledger-row-main ledger-name" to={`/conversions/${conversion.id}`}>{conversion.name}</Link>
            <span className="tabular">
              {summary.current.conversions.toLocaleString()}
              <span className="cva-muted"> · {formatRate(summary.current.rate)}</span>
            </span>
          </li>
        ))}
      </ul>
    </LedgerSection>
  );
};

export default ConversionsTile;
