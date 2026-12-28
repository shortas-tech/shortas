import React, { useCallback, useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { Code2, Plus } from 'lucide-react';
import { apiService, ConversionDto } from '../../services/api';
import LedgerSection, { LoadError } from '../LedgerSection';
import LoadingSpinner from '../LoadingSpinner';
import LifecycleActions from './LifecycleActions';
import StatusBadge from './StatusBadge';
import { ConversionPageProps } from './Conversions';
import { SuspendedBadge, SuspendedWorkspaceHint, UpgradeHint } from '../plans/PlanHints';

export const ACTIVATING_POLL_MS = 4000;

const ConversionList: React.FC<ConversionPageProps> = ({ workspaceId, canManage, entitled = true, suspended = false }) => {
  const [conversions, setConversions] = useState<ConversionDto[] | null>(null);
  const [error, setError] = useState(false);

  const load = useCallback(async () => {
    try {
      setConversions(await apiService.conversions.list(workspaceId));
      setError(false);
    } catch (err) {
      console.error('Failed to load conversions:', err);
      setError(true);
    }
  }, [workspaceId]);

  useEffect(() => { load(); }, [load]);

  const activating = conversions?.some((c) => c.status === 'Activating');
  useEffect(() => {
    if (!activating) return;
    const timer = setInterval(load, ACTIVATING_POLL_MS);
    return () => clearInterval(timer);
  }, [activating, load]);

  const replace = (changed: ConversionDto) =>
    setConversions((list) => list && list.map((c) => (c.id === changed.id ? changed : c)));

  return (
    <div className="container">
      <div className="page-header">
        <div className="page-title-section">
          <h1 className="page-title">Conversions</h1>
          <p className="page-subtitle">Track signups, orders and other goals reached from your short links</p>
        </div>
        {canManage && entitled && (
          <div className="page-actions">
            <Link className="btn btn-primary" to="/conversions/new">
              <Plus size={16} />
              New Conversion
            </Link>
          </div>
        )}
      </div>

      {!entitled && <UpgradeHint entitlement="conversions" message="Conversion tracking is not included in this workspace Owner's plan. Existing conversions are paused." />}
      {suspended && <SuspendedWorkspaceHint />}
      {error && <LoadError title="Error Loading Conversions" message="Failed to load conversions." onRetry={load} />}
      {!conversions && !error && <LoadingSpinner message="Loading conversions..." />}
      {conversions && (conversions.length > 0 || !error) && (
        <LedgerSection
          title="All conversions"
          summary={`${conversions.length} conversion${conversions.length === 1 ? '' : 's'}`}
        >
          {conversions.length === 0 ? (
            <div className="ledger-empty">
              <h4 className="ledger-title">No conversions</h4>
              {canManage && entitled
                ? 'Create one to see which links lead to results.'
                : 'An Owner or Admin of this workspace can create them.'}
            </div>
          ) : (
            <table className="ledger-table cv-list" role="table">
              <thead>
                <tr role="row">
                  <th role="columnheader">Name</th>
                  <th role="columnheader">Status</th>
                  <th role="columnheader">Steps</th>
                  <th role="columnheader">Routes</th>
                  <th role="columnheader">Window</th>
                  <th role="columnheader" aria-label="Actions" />
                </tr>
              </thead>
              <tbody>
                {conversions.map((c) => (
                  <tr key={c.id} role="row">
                    <td role="cell" className="cv-list-name">
                      <Link className="ledger-name" title={c.name} to={`/conversions/${c.id}`}>{c.name}</Link>
                    </td>
                    <td role="cell">
                      <span className="cv-badges">
                        <StatusBadge status={c.status} />
                        {c.suspended_by_plan && <SuspendedBadge />}
                      </span>
                    </td>
                    <td role="cell" className="cv-list-steps">{c.steps.map((s) => s.name).join(' → ')}</td>
                    <td role="cell" className="cv-list-extra" data-label="Routes">{c.route_ids ? c.route_ids.length : 'All'}</td>
                    <td role="cell" className="cv-list-extra" data-label="Window">{c.window_days} days</td>
                    <td role="cell" className="cv-list-actions">
                      <div className="ledger-row-actions">
                        {/* The name opens the conversion; Edit lives on its page. */}
                        <Link className="btn btn-sm btn-outline" to={`/conversions/${c.id}/install`}>
                          <Code2 size={14} aria-hidden />
                          Install
                        </Link>
                        {canManage && <LifecycleActions conversion={c} onChange={replace} canActivate={entitled} />}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </LedgerSection>
      )}
    </div>
  );
};

export default ConversionList;
