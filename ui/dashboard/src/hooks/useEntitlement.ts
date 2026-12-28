import { useWorkspace } from '../contexts/WorkspaceContext';
import { EntitlementKey, EntitlementValue, hasRoom, isEnabled, isOverClickLimit } from '../utils/plans';

export interface EntitlementState {
  /** Whether the entitlements are known yet. */
  loaded: boolean;
  value: EntitlementValue | undefined;
  /** Shown as locked, with an upgrade hint. Never true before loading. */
  locked: boolean;
  /** For limits with known usage: whether one more fits. */
  hasRoom: boolean;
  used?: number;
}

export const WORKSPACE_SCOPED: EntitlementKey[] = ['conversions', 'api', 'workspace_members', 'routes', 'monthly_clicks'];

/**
 * What the plan allows for `key`, for display. Workspace-scoped keys
 * (`conversions`, `api`, `workspace_members`, `routes`, `monthly_clicks`) use
 * the current workspace's Owner's plan; the others use the signed-in user's own
 * plan, since a domain or a new workspace belongs to the user who creates it.
 *
 * For `monthly_clicks`, `locked` means analytics are paused: clicks exceed
 * the limit. Reaching it exactly does not lock anything.
 */
export function useEntitlement(key: EntitlementKey): EntitlementState {
  const { entitlements, plan } = useWorkspace();
  const workspaceScoped = WORKSPACE_SCOPED.includes(key);
  const values = workspaceScoped ? entitlements?.entitlements.values : plan?.entitlements.values;
  if (!values) {
    return { loaded: false, value: undefined, locked: false, hasRoom: true };
  }
  if (key === 'routes' && !entitlements?.route_usage) {
    // Usage not reported: leave it to the API to refuse.
    return { loaded: true, value: values[key], locked: false, hasRoom: true };
  }
  if (key === 'monthly_clicks') {
    const usage = entitlements?.click_usage;
    const over = isOverClickLimit(values, usage);
    return { loaded: true, value: values[key], locked: over, hasRoom: !over, used: usage?.used ?? undefined };
  }
  const used =
    key === 'workspace_members'
      ? entitlements?.member_usage.used
      : key === 'routes'
        ? entitlements?.route_usage?.used
        : plan?.usage[key]?.used;
  const room = used === undefined ? isEnabled(values, key) : hasRoom(values, key, used);
  return {
    loaded: true,
    value: values[key],
    locked: used === undefined ? !isEnabled(values, key) : !room,
    hasRoom: room,
    used,
  };
}

/** Whether the current workspace is read-only because of its Owner's plan. */
export function useWorkspaceSuspended(): boolean {
  const { entitlements } = useWorkspace();
  return entitlements?.suspended ?? false;
}

/**
 * Whether the signed-in user owns the current workspace. Workspace-scoped
 * entitlements follow the Owner's plan, so only the Owner can upgrade them;
 * a member buying a plan for themselves would not change what the workspace
 * allows. True when unknown.
 */
export function useOwnsCurrentWorkspace(): boolean {
  const { workspaces, currentWorkspaceId } = useWorkspace();
  const current = workspaces?.find((ws) => ws.id === currentWorkspaceId);
  return !current || (current.user_role !== 'Admin' && current.user_role !== 'Member');
}
