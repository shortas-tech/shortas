import { RouteDto, WorkspaceDto, RouteSort } from '../../services/api';
import { getRouteImagesBaseUrl } from '../../config/runtimeEnv';

export const ROUTES_PAGE_SIZE = 50;

export type RouteStatusFilter = 'all' | 'active' | 'inactive' | 'blocked';
export type ClicksPeriod = '7d' | '30d' | '90d';

/** What the route table shows: shared by the table and the rail. */
export interface RoutesQuery {
  search: string;
  status: RouteStatusFilter;
  sort: RouteSort;
  page: number;
}

export const DEFAULT_ROUTES_QUERY: RoutesQuery = {
  search: '',
  status: 'all',
  sort: 'created_desc',
  page: 1,
};

/** The status value the routes API matches exactly, or undefined for all. */
export const statusParam = (status: RouteStatusFilter): string | undefined => {
  switch (status) {
    case 'active': return 'Active';
    case 'inactive': return 'Inactive';
    case 'blocked': return 'Blocked';
    default: return undefined;
  }
};

export const PERIOD_DAYS: Record<ClicksPeriod, number> = { '7d': 7, '30d': 30, '90d': 90 };

export const isRouteBlocked = (status: string): boolean =>
  status.toLowerCase().startsWith('blocked');

export const statusBadgeClass = (status: string): string => {
  if (isRouteBlocked(status)) return 'badge-error';
  if (status.toLowerCase() === 'active') return 'badge-success';
  return 'badge-secondary';
};

export const statusLabel = (status: string): string =>
  isRouteBlocked(status) ? 'Blocked' : status;

/** The status the route is served with: an administrator's block wins. */
export const effectiveStatus = (route: RouteDto): string =>
  route.admin_blocked ? 'Blocked' : route.status;

/** Threat types from Safe Browsing, in words. */
const THREAT_LABELS: Record<string, string> = {
  MALWARE: 'malware',
  SOCIAL_ENGINEERING: 'phishing',
  UNWANTED_SOFTWARE: 'unwanted software',
  POTENTIALLY_HARMFUL_APPLICATION: 'a harmful app',
};

/**
 * Why a blocked route is blocked, and that only an administrator can lift
 * the block. Null for a route that is not blocked.
 */
export const blockNote = (route: RouteDto): string | null => {
  if (route.admin_blocked) {
    return 'Blocked by an administrator. Contact support to have it reviewed.';
  }
  if (!isRouteBlocked(route.status)) return null;
  const threat = route.block_reason ? THREAT_LABELS[route.block_reason] ?? route.block_reason.toLowerCase() : null;
  return `${threat ? `Blocked by a safety check: ${threat}.` : 'Blocked by a safety check.'} Only an administrator can lift the block; contact support.`;
};

/** The route's public short URL, e.g. https://sho.rt/abc. */
export const shortUrl = (route: RouteDto): string => {
  const domain = route.domain?.name || 'example.com';
  return `https://${domain}/${route.link.replace(/^\//, '')}`;
};

export const faviconUrl = (route: RouteDto, refreshKey: number): string | null => {
  if (!route.properties?.owner_id || !route.id) return null;
  return `${getRouteImagesBaseUrl()}/route-images/${route.properties.owner_id}/${route.id}/fav.ico${refreshKey ? `?t=${refreshKey}` : ''}`;
};

/** The host and path of a destination, without its scheme. */
export const displayDest = (dest: string): string => dest.replace(/^https?:\/\//i, '');

/**
 * The workspaces a route of `currentId` can be moved to: those of the same
 * Owner in which the user is Owner or Admin, unless a plan suspends them.
 */
export const moveTargets = (workspaces: WorkspaceDto[], currentId: string | null): WorkspaceDto[] => {
  const owner = workspaces.find((w) => w.id === currentId)?.owner_id;
  if (!owner) return [];
  return workspaces.filter(
    (w) =>
      w.id !== currentId &&
      w.owner_id === owner &&
      (w.user_role === 'Owner' || w.user_role === 'Admin') &&
      !w.suspended_by_plan &&
      !w.membership_suspended
  );
};
