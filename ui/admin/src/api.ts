import axios from 'axios';
import { apiUrl } from './config/runtimeEnv';
import { token } from './config/auth';

const http = axios.create({ baseURL: apiUrl() });

http.interceptors.request.use(async (config) => {
  const bearer = await token();
  if (bearer) config.headers.Authorization = `Bearer ${bearer}`;
  return config;
});

/** The API's message for a failed request, or a generic one. */
export function errorMessage(error: unknown): string {
  const data = (error as { response?: { data?: { message?: string } } })?.response?.data;
  if (data?.message) return data.message;
  return error instanceof Error ? error.message : 'Something went wrong';
}

/** Whether the API refused a change because something else changed first. */
export const isConflict = (error: unknown): boolean =>
  (error as { response?: { status?: number } })?.response?.status === 409;

export interface Page<T> {
  items: T[];
  nextCursor?: string | null;
}

/** How visitors are served, in order of precedence. */
export type RouteStatus = 'active' | 'safety' | 'admin' | 'plan';

export const STATUS_LABELS: Record<RouteStatus, string> = {
  active: 'Active',
  safety: 'Blocked by safety check',
  admin: 'Blocked by administrator',
  plan: 'Suspended by plan',
};

export interface Overview {
  users: number;
  blockedUsers: number;
  usersByPlan: { planId: string; key: string; name: string; users: number }[];
  workspaces: number;
  domains: number;
  routes: { total: number } & Record<RouteStatus, number>;
  /** Safety blocks without a decision; absent from an API older than the panel. */
  waitingForReview?: number;
  generatedAt: string;
}

export interface AdminUser {
  id: string;
  email: string;
  name?: string | null;
  planId: string;
  planKey: string;
  planName: string;
  /** Absent from an API older than the panel. */
  grants?: Pick<Grant, 'key' | 'value'>[];
  createdAt: string;
  isAdmin: boolean;
  blockedAt?: string | null;
  blockedReason?: string | null;
  blockedBy?: string | null;
  blockedByEmail?: string | null;
  ownedWorkspaces: number;
  routes: number;
}

export interface AdminUserDetail extends AdminUser {
  workspaces: { id: string; name: string; type: string; members: number; routes: number }[];
}

/** A threat found at one of a route's destinations. */
export interface Finding {
  url: string;
  threat: string;
}

/** The evidence for a safety block or an approval, and the decision on it. */
export interface RouteSafety {
  /** When `clearedAt` is set, what was flagged before. Empty when it isn't known. */
  findings: Finding[];
  flaggedSince?: string | null;
  lastCheckedAt?: string | null;
  /** Since when checks find nothing any more. */
  clearedAt?: string | null;
  waitingSince?: string | null;
  decision?: 'kept' | 'allowed' | null;
  decidedFindings: Finding[];
  decidedBy?: string | null;
  decidedByEmail?: string | null;
  decidedAt?: string | null;
  decisionReason?: string | null;
}

export interface AdminRoute {
  id: string;
  link: string;
  dest?: string | null;
  domainId?: string | null;
  domain?: string | null;
  status: RouteStatus;
  /** These two stand whatever the status; absent from an API older than the panel. */
  safetyBlocked?: boolean;
  planSuspended?: boolean;
  threat?: string | null;
  /** Only with a safety block or an approval. */
  safety?: RouteSafety | null;
  adminBlockedAt?: string | null;
  adminBlockReason?: string | null;
  adminBlockedBy?: string | null;
  adminBlockedByEmail?: string | null;
  ownerBlocked: boolean;
  workspaceId?: string | null;
  workspace?: string | null;
  ownerId?: string | null;
  ownerEmail?: string | null;
  createdAt: string;
}

/** The result of the last DNS check. Shared domains are not checked. */
export type DnsStatus = 'verified' | 'failed' | 'pending' | 'shared';

export interface AdminDomain {
  id: string;
  name: string;
  dnsStatus: DnsStatus;
  dnsReason?: string | null;
  lastCheckAt?: string | null;
  nextCheckAt?: string | null;
  planSuspended: boolean;
  /** Absent for a shared domain. */
  ownerId?: string | null;
  ownerEmail?: string | null;
  ownerBlocked: boolean;
  routes: number;
  createdAt: string;
}

export interface AdminDomainDetail extends AdminDomain {
  /** `unknown` when the router's API did not answer. */
  certificate: { state: 'valid' | 'expired' | 'none' | 'unknown'; expiresAt?: string | null };
  /** Absent for a shared domain, and when they cannot be read now. */
  records?: { txtName: string; txtValue?: string | null; ipv4: string[]; ipv6: string[] } | null;
}

export interface AdminWorkspace {
  id: string;
  name: string;
  type: string;
  ownerId?: string | null;
  ownerEmail?: string | null;
  ownerBlocked: boolean;
  members: number;
  routes: number;
  planSuspended: boolean;
  createdAt: string;
}

export interface Member {
  userId: string;
  /** Absent if they are no longer a user. */
  email?: string | null;
  name?: string | null;
  role: string;
  joinedAt: string;
  planSuspended: boolean;
}

export interface Invitation {
  id: string;
  email: string;
  role: string;
  invitedBy: string;
  invitedByEmail?: string | null;
  createdAt: string;
  expiresAt: string;
}

export interface AuditEntry {
  id: string;
  at: string;
  actorId: string;
  actorEmail?: string | null;
  action: string;
  targetType: 'plan' | 'user' | 'route';
  targetId: string;
  /** The target's current name; absent when it is gone. */
  targetLabel?: string | null;
  before?: unknown;
  after?: unknown;
  reason?: string | null;
}

export type EntitlementKey =
  | 'conversions'
  | 'mcp'
  | 'api'
  | 'custom_domains'
  | 'workspaces'
  | 'workspace_members'
  | 'routes'
  | 'monthly_clicks';

/** true/false for flags; a count, or null for unlimited, for limits. */
export type EntitlementValue = boolean | number | null;

/** Flags are on or off; limits are counts. As the API defines them. */
export const ENTITLEMENT_KINDS: Record<EntitlementKey, 'flag' | 'limit'> = {
  conversions: 'flag',
  mcp: 'flag',
  api: 'flag',
  custom_domains: 'limit',
  workspaces: 'limit',
  workspace_members: 'limit',
  routes: 'limit',
  monthly_clicks: 'limit',
};

export const ENTITLEMENT_KEYS = Object.keys(ENTITLEMENT_KINDS) as EntitlementKey[];

/**
 * A grant's value from what an administrator typed, checked as the API
 * checks it: `true` or `false` for a flag; a whole number of 0 or more, or
 * `unlimited`, for a limit. Throws a message naming the key otherwise.
 */
export function parseGrant(key: EntitlementKey, raw: string): EntitlementValue {
  const value = raw.trim().toLowerCase();
  if (ENTITLEMENT_KINDS[key] === 'flag') {
    if (value === 'true' || value === 'on') return true;
    if (value === 'false' || value === 'off') return false;
    throw new Error(`'${key}' is a feature: enter true or false`);
  }
  if (value === 'unlimited' || value === 'null') return null;
  if (/^\d+$/.test(value)) return Number(value);
  throw new Error(`'${key}' is a limit: enter a whole number of 0 or more, or unlimited`);
}

export function formatValue(value: EntitlementValue | undefined): string {
  if (value === undefined) return '—';
  if (value === null) return 'unlimited';
  if (typeof value === 'boolean') return value ? 'on' : 'off';
  return value.toLocaleString();
}

/** Shown to customers. What is charged is set in the payment provider. */
export interface PlanPrice {
  amountCents: number;
  currency: string;
  interval: 'month' | 'year';
}

export const formatPrice = (price: PlanPrice | null | undefined): string =>
  price ? `${(price.amountCents / 100).toFixed(2)} ${price.currency.toUpperCase()} per ${price.interval}` : 'none';

export type EntitlementValues = Partial<Record<EntitlementKey, EntitlementValue>>;

/** What an administrator can set on a plan. Its key is fixed once created. */
export interface PlanInput {
  key: string;
  name: string;
  price?: PlanPrice | null;
  isDefault: boolean;
  /** A key left out is off, or 0. */
  entitlements: EntitlementValues;
}

export interface Plan extends PlanInput {
  id: string;
}

export interface AdminPlan extends Plan {
  /** Sent back as it came with an edit, so that an outdated one is refused. */
  updatedAt: string;
  /** How many users are on it. */
  users: number;
  /** Billing sells it, so it cannot be deleted. */
  linkedToPayment: boolean;
}

type Resources = Record<'routes' | 'domains' | 'workspaces' | 'members' | 'conversions', number>;
type Features = Record<'conversions' | 'mcp' | 'api', number>;

/** What storing new values for a plan would do to the users on it. */
export interface PlanImpact {
  users: number;
  affectedUsers: number;
  suspends: Resources;
  restores: Resources;
  /** Routes that redirect now and would not, those on a suspended domain included. */
  routesStopping: number;
  routesStarting: number;
  losing: Features;
  gaining: Features;
}

export interface Grant {
  key: EntitlementKey;
  value: EntitlementValue;
  createdBy: string;
  createdAt: string;
}

/** A user's plan, effective entitlements and grants (`admin/users/{id}/plan`). */
export interface UserPlan {
  plan: Plan;
  entitlements: { planKey: string; values: Partial<Record<EntitlementKey, EntitlementValue>> };
  grants: Grant[];
  /** For the limits counted per user. */
  usage?: Partial<Record<EntitlementKey, { used: number; suspended: number }>>;
  /** `used` is null while the click count cannot be read. */
  clickUsage?: { used: number | null; resetsAt: string };
  managedByBilling: boolean;
  billingNote?: string;
}

type Query = Record<string, string | number | boolean | undefined | null>;

function params(query: Query): Record<string, string> {
  return Object.fromEntries(
    Object.entries(query)
      .filter(([, v]) => v !== undefined && v !== null && v !== '')
      .map(([k, v]) => [k, String(v)])
  );
}

const path = (value: string) => encodeURIComponent(value);

export const api = {
  overview: async (): Promise<Overview> => (await http.get('/admin/overview')).data,

  users: async (query: { q?: string; plan?: string; blocked?: boolean; cursor?: string }): Promise<Page<AdminUser>> =>
    (await http.get('/admin/users', { params: params(query) })).data,
  user: async (id: string): Promise<AdminUserDetail> => (await http.get(`/admin/users/${path(id)}`)).data,
  userPlan: async (id: string): Promise<UserPlan> => (await http.get(`/admin/users/${path(id)}/plan`)).data,
  plans: async (): Promise<AdminPlan[]> => (await http.get('/admin/plans')).data,
  plan: async (id: string): Promise<AdminPlan> => (await http.get(`/admin/plans/${path(id)}`)).data,
  createPlan: async (plan: PlanInput): Promise<Plan> => (await http.post('/admin/plans', plan)).data,
  /** Refused with a conflict when the plan is no longer the one of `updatedAt`. */
  updatePlan: async (id: string, plan: PlanInput & { updatedAt: string }): Promise<void> => {
    await http.put(`/admin/plans/${path(id)}`, plan);
  },
  previewPlan: async (id: string, entitlements: EntitlementValues): Promise<PlanImpact> =>
    (await http.post(`/admin/plans/${path(id)}/preview`, { entitlements })).data,
  deletePlan: async (id: string): Promise<void> => {
    await http.delete(`/admin/plans/${path(id)}`);
  },
  setPlan: async (id: string, planId: string): Promise<void> => {
    await http.put(`/admin/users/${path(id)}/plan`, { planId });
  },
  setGrant: async (id: string, key: EntitlementKey, value: EntitlementValue): Promise<void> => {
    await http.put(`/admin/users/${path(id)}/grants/${key}`, { value });
  },
  deleteGrant: async (id: string, key: EntitlementKey): Promise<void> => {
    await http.delete(`/admin/users/${path(id)}/grants/${key}`);
  },
  blockUser: async (id: string, reason: string): Promise<void> => {
    await http.post(`/admin/users/${path(id)}/block`, { reason });
  },
  unblockUser: async (id: string, reason: string): Promise<void> => {
    await http.post(`/admin/users/${path(id)}/unblock`, { reason });
  },

  routes: async (query: {
    status?: RouteStatus | '';
    threat?: string;
    owner?: string;
    domain?: string;
    workspace?: string;
    /** Only routes allowed although they are flagged. */
    allowed?: boolean;
    q?: string;
    cursor?: string;
  }): Promise<Page<AdminRoute>> => (await http.get('/admin/routes', { params: params(query) })).data,
  route: async (id: string): Promise<AdminRoute> => (await http.get(`/admin/routes/${path(id)}`)).data,
  blockRoute: async (id: string, reason: string): Promise<void> => {
    await http.post(`/admin/routes/${path(id)}/block`, { reason });
  },
  /** `findings` are what was reviewed: required when the route has a safety block. */
  unblockRoute: async (id: string, reason: string, findings?: Finding[]): Promise<void> => {
    await http.post(`/admin/routes/${path(id)}/unblock`, { reason, findings });
  },
  reviews: async (query: { cursor?: string }): Promise<Page<AdminRoute>> =>
    (await http.get('/admin/reviews', { params: params(query) })).data,
  keepBlocked: async (id: string, reason: string, findings: Finding[]): Promise<void> => {
    await http.post(`/admin/routes/${path(id)}/keep-blocked`, { reason, findings });
  },

  domains: async (query: {
    q?: string;
    status?: DnsStatus | '';
    suspended?: string;
    owner?: string;
    cursor?: string;
  }): Promise<Page<AdminDomain>> => (await http.get('/admin/domains', { params: params(query) })).data,
  domain: async (id: string): Promise<AdminDomainDetail> => (await http.get(`/admin/domains/${path(id)}`)).data,
  workspaces: async (query: {
    q?: string;
    suspended?: string;
    owner?: string;
    cursor?: string;
  }): Promise<Page<AdminWorkspace>> => (await http.get('/admin/workspaces', { params: params(query) })).data,
  workspace: async (id: string): Promise<AdminWorkspace> => (await http.get(`/admin/workspaces/${path(id)}`)).data,
  members: async (id: string, query: { limit?: number; cursor?: string }): Promise<Page<Member>> =>
    (await http.get(`/admin/workspaces/${path(id)}/members`, { params: params(query) })).data,
  invitations: async (id: string, query: { limit?: number; cursor?: string }): Promise<Page<Invitation>> =>
    (await http.get(`/admin/workspaces/${path(id)}/invitations`, { params: params(query) })).data,

  audit: async (query: {
    actor?: string;
    action?: string;
    targetType?: string;
    targetId?: string;
    from?: string;
    to?: string;
    limit?: number;
    cursor?: string;
  }): Promise<Page<AuditEntry>> => (await http.get('/admin/audit', { params: params(query) })).data,
};

/** "1 route", "40 routes". */
export const count = (n: number, noun: string): string => `${n.toLocaleString()} ${noun}${n === 1 ? '' : 's'}`;

/** The short URL of a route. */
export const shortUrl = (route: Pick<AdminRoute, 'domain' | 'link'>): string =>
  route.domain ? `https://${route.domain}/${route.link.replace(/^\//, "")}` : route.link;
