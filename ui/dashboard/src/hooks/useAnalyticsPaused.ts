import { useEffect, useState } from 'react';
import { useWorkspace } from '../contexts/WorkspaceContext';
import { EntitlementDenial, isOverClickLimit, onUpgradeRequired } from '../utils/plans';

/** Why analytics are paused in the current workspace. */
export interface AnalyticsPause {
  /** The Owner's `monthly_clicks` limit, when known. */
  limit: number | null;
  /** The Owner's clicks this month, when known. */
  used: number | null;
  /** When the count resets, when known. */
  resetsAt: string | null;
}

/**
 * Analytics are paused while the current workspace's Owner has more clicks
 * this month than their plan's `monthly_clicks`. Known from the workspace
 * entitlements, or from an analytics request the API just refused for it.
 * `null` when analytics are available.
 */
export function useAnalyticsPaused(): AnalyticsPause | null {
  const { entitlements, currentWorkspaceId } = useWorkspace();
  const [denied, setDenied] = useState<EntitlementDenial | null>(null);

  useEffect(() => setDenied(null), [currentWorkspaceId]);
  useEffect(
    () => onUpgradeRequired((denial) => {
      if (denial.key === 'monthly_clicks') setDenied(denial);
    }),
    []
  );

  const values = entitlements?.entitlements.values;
  const usage = entitlements?.click_usage;
  const over = isOverClickLimit(values, usage);

  // Fresh entitlements that know the count and are within the limit win
  // over an earlier refusal: the limit was raised or the month reset.
  useEffect(() => {
    if (usage?.used != null && !over) setDenied(null);
  }, [usage?.used, over]);

  if (over) {
    return { limit: values?.monthly_clicks as number, used: usage!.used, resetsAt: usage!.resets_at };
  }
  if (denied) {
    return {
      limit: typeof denied.value === 'number' ? denied.value : null,
      used: denied.usage ?? null,
      resetsAt: usage?.resets_at ?? null,
    };
  }
  return null;
}
