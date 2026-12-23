import React from 'react';
import { Link } from 'react-router-dom';
import { Lock } from 'lucide-react';
import { EntitlementKey, entitlementLabel, formatResetDate } from '../../utils/plans';
import type { AnalyticsPause } from '../../hooks/useAnalyticsPaused';
import { useOwnsCurrentWorkspace, WORKSPACE_SCOPED } from '../../hooks/useEntitlement';

/** Where the plan, its limits and usage are shown. */
export const PLAN_PAGE = '/settings#plan';

/** Said instead of the upgrade link to someone who does not own the workspace. */
export const OWNER_UPGRADES = 'Only the workspace Owner can upgrade their plan.';

interface UpgradeHintProps {
  entitlement: EntitlementKey;
  /** Overrides the default sentence. */
  message?: string;
  /**
   * Whether the viewer owns the workspace the hint is about. Defaults to the
   * current workspace's Owner for workspace-scoped entitlements, and to true
   * for the user's own ones.
   */
  viewerIsOwner?: boolean;
}

/**
 * A locked feature: what the plan lacks, and where to upgrade it. Members
 * are not sent to their own plan for a limit of the Owner's plan.
 */
export const UpgradeHint: React.FC<UpgradeHintProps> = ({ entitlement, message, viewerIsOwner }) => {
  const ownsCurrent = useOwnsCurrentWorkspace();
  const canUpgrade = viewerIsOwner ?? (!WORKSPACE_SCOPED.includes(entitlement) || ownsCurrent);
  return (
    <div className="alert alert-info upgrade-hint" role="note" data-entitlement={entitlement}>
      <Lock size={16} aria-hidden />{' '}
      {message ?? `${entitlementLabel(entitlement)} is not included in your plan.`}{' '}
      {canUpgrade ? <Link to={PLAN_PAGE}>Upgrade your plan</Link> : OWNER_UPGRADES}
    </div>
  );
};

/** A small lock beside a nav item or button the plan does not allow. */
export const LockMark: React.FC<{ entitlement: EntitlementKey }> = ({ entitlement }) => (
  <Lock
    size={12}
    className="plan-lock"
    aria-label={`${entitlementLabel(entitlement)}: upgrade required`}
    data-testid={`plan-lock-${entitlement}`}
  />
);

/** Marks something the owner's plan suspended. */
export const SuspendedBadge: React.FC<{ title?: string }> = ({ title }) => (
  <span className="status-label wait" title={title ?? 'Suspended because the plan allows fewer. Upgrade or swap to restore it.'}>
    Suspended by plan
  </span>
);

/** The read-only notice for a workspace its Owner's plan suspended. */
export const SuspendedWorkspaceHint: React.FC = () => (
  <UpgradeHint
    entitlement="workspaces"
    message="This workspace is read-only because its Owner's plan allows fewer workspaces."
  />
);

/** Shown instead of charts while the Owner is over their monthly click limit. */
export const AnalyticsPausedPanel: React.FC<{ pause: AnalyticsPause }> = ({ pause }) => {
  const canUpgrade = useOwnsCurrentWorkspace();
  const count = (n: number) => n.toLocaleString('en-US');
  const over = pause.used != null && pause.limit != null
    ? `This workspace's links received ${count(pause.used)} clicks this month, more than the ${count(pause.limit)} its Owner's plan includes.`
    : "This workspace's links received more clicks this month than its Owner's plan includes.";
  const back = pause.resetsAt
    ? `Analytics come back on ${formatResetDate(pause.resetsAt)}, or as soon as the plan allows more clicks.`
    : 'Analytics come back when the month resets, or as soon as the plan allows more clicks.';
  return (
    <div className="ledger-section analytics-paused" role="note" data-entitlement="monthly_clicks" data-testid="analytics-paused">
      <h3 className="ledger-title">
        <Lock size={16} aria-hidden /> Analytics are paused
      </h3>
      <p>{over}</p>
      <p>Links keep working and every click is still recorded. {back}</p>
      {canUpgrade ? (
        <Link className="btn btn-primary btn-sm" to={PLAN_PAGE}>Upgrade your plan</Link>
      ) : (
        <p>{OWNER_UPGRADES}</p>
      )}
    </div>
  );
};
