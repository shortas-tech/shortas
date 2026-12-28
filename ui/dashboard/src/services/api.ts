import axios, { AxiosInstance, AxiosRequestConfig } from 'axios';
import { getToken, updateToken, isAuthenticated, isInitialized } from '../config/auth';
import { getProxyApiUrl } from '../config/runtimeEnv';
import { useMockData, mockAnalytics, mockRoutes, mockUserSettings } from '../config/development';
import { getCountryDisplayName } from '../utils/countries';
import type { DeviceType } from '../utils/deviceType';
import {
  denialOf, EntitlementKey, EntitlementValue, EntitlementValues, upgradeMessage, UPGRADE_REQUIRED_EVENT,
} from '../utils/plans';

/** Dispatched on `window` when the API refuses a request because a system administrator blocked the account. */
export const ACCOUNT_SUSPENDED_EVENT = 'shortas:account-suspended';

/** Whether a failed request was refused because the account is suspended. */
export const isAccountSuspended = (error: unknown): boolean =>
  (error as { response?: { status?: number; data?: { code?: string } } })?.response?.status === 403 &&
  (error as { response?: { data?: { code?: string } } }).response?.data?.code === 'ACCOUNT_SUSPENDED';

/** Dispatched on `window` when the API refuses a request because the current Terms have not been accepted. */
export const TERMS_NOT_ACCEPTED_EVENT = 'shortas:terms-not-accepted';

const isTermsNotAccepted = (error: any): boolean =>
  error?.response?.status === 403 && error.response.data?.code === 'TERMS_NOT_ACCEPTED';

export interface TermsStatus {
  /** The current version, a date. */
  version: string;
  /** The user has to accept it: the API refuses everything else until then. */
  required: boolean;
  /** The user accepted an earlier version. */
  previously_accepted: boolean;
}

/** The signed-in user as the API sees them. */
export interface CurrentUser {
  id: string;
  email?: string;
  name?: string;
  is_admin: boolean;
  /** A system administrator blocked the account. */
  is_blocked: boolean;
  /** Absent when this environment has no Terms to accept. */
  terms?: TermsStatus;
}

// API base URLs (runtime from env.js when in Docker)
const PROXY_API_URL = getProxyApiUrl();
const ROUTER_API_URL = `${PROXY_API_URL}/api/v1`;
const AGGREGATOR_API_URL = `${PROXY_API_URL}/api/aggregator/v1`;

// Create axios instances
const createApiInstance = (baseURL: string): AxiosInstance => {
  const instance = axios.create({
    baseURL,
    timeout: 10000,
    headers: {
      'Content-Type': 'application/json',
    },
  });

  // Request interceptor to add auth token
  instance.interceptors.request.use(
    async (config) => {
      try {
        // Check if Keycloak is initialized and user is authenticated
        if (!isInitialized()) {
          return Promise.reject(new Error('Keycloak not initialized'));
        }

        if (!isAuthenticated()) {
          return Promise.reject(new Error('User not authenticated'));
        }

        const token = getToken();
        if (!token) {
          return Promise.reject(new Error('No authentication token available'));
        }

        // Try to refresh the token, but fall back to the current token if refresh fails
        try {
          await updateToken(30);
        } catch {
          // Token refresh failed (e.g. Keycloak unreachable) — use existing token
        }
        const currentToken = getToken();
        if (currentToken) {
          config.headers.Authorization = `Bearer ${currentToken}`;
        }
      } catch (error) {
        console.error('Failed to set auth token:', error);
        return Promise.reject(error);
      }
      return config;
    },
    (error) => {
      return Promise.reject(error);
    }
  );

  // Response interceptor for error handling
  instance.interceptors.response.use(
    (response) => response,
    (error) => {
      if (error.response?.status === 401) {
        // Token expired or invalid, redirect to logged out page
        window.location.href = '/logged-out';
      }
      // The plan refused the action: show a hint naming what to upgrade, and
      // let whoever shows entitlements reload them (ours may be stale).
      const denial = denialOf(error);
      if (denial) {
        error.response.data.message = upgradeMessage(denial);
        window.dispatchEvent(new CustomEvent(UPGRADE_REQUIRED_EVENT, { detail: denial }));
      }
      // A system administrator blocked the account: the app shows the
      // suspended screen instead of the dashboard.
      if (isAccountSuspended(error)) {
        window.dispatchEvent(new CustomEvent(ACCOUNT_SUSPENDED_EVENT));
      }
      // The Terms changed while the dashboard was open.
      if (isTermsNotAccepted(error)) {
        window.dispatchEvent(new CustomEvent(TERMS_NOT_ACCEPTED_EVENT));
      }
      return Promise.reject(error);
    }
  );

  return instance;
};

// API instances
export const routerApi = createApiInstance(ROUTER_API_URL);
export const aggregatorApi = createApiInstance(AGGREGATOR_API_URL);

// Instance for endpoints that work without auth (e.g. previewing an invite
// link before the visitor has logged in). Attaches a token when one happens
// to be available, but never rejects or redirects when it isn't.
export const publicApi = axios.create({
  baseURL: ROUTER_API_URL,
  timeout: 10000,
  headers: { 'Content-Type': 'application/json' },
});
publicApi.interceptors.request.use(async (config) => {
  try {
    if (isInitialized() && isAuthenticated()) {
      const token = getToken();
      if (token) config.headers.Authorization = `Bearer ${token}`;
    }
  } catch {
    // Not authenticated - proceed without a token.
  }
  return config;
});

// Conditional Routing Types
export interface Expression {
  default_operator?: 'And' | 'Or';
  ua?: StringCondition;
  os?: StringCondition;
  device?: StringCondition;
  lang?: StringCondition;
  country?: StringCondition;
  date?: DateCondition;
  rnd?: NumericCondition;
  day_of_week?: NumericCondition;
  day_of_month?: NumericCondition;
  month?: NumericCondition;
  and?: Expression[];
  or?: Expression[];
}

export interface StringCondition {
  eq?: string;
  starts?: string;
  ends?: string;
  in?: string[];
}

export interface NumericCondition {
  eq?: number;
  gt?: number;
  lt?: number;
  in?: number[];
}

export interface DateCondition {
  eq?: string;
  gt?: string;
  lt?: string;
  in?: string[];
}

export interface ConditionalRouting {
  key: string;
  condition: Expression;
  dest?: string;  // Destination URL stored inline in the policy
}

export interface ConditionRouteDto {
  dest: string;           // Destination URL for this condition
  condition: Expression;  // Matching conditions
}

export interface ChallengeRouting {
  type?: string;
  title?: string;
  message?: string;
}

export interface FileRouting {
  path?: string;
  mime_type?: string;
}

// Wire shape matches `api`'s RoutingPolicyDto, an internally
// tagged enum (`#[serde(tag = "type")]`) — the discriminant lives in a
// `type` field, not as the sole object key.
export type RoutingPolicy =
  | 'Basic'
  | 'Mirroring'
  | { type: 'Conditional'; conditions: ConditionalRouting[] }
  | { type: 'Challenge'; challenge?: ChallengeRouting }
  | { type: 'File'; file?: FileRouting };

// API Types
export interface RouteProperties {
  route_id: string;
  domain_id: string;
  owner_id: string;
  creator_id?: string;
  workspace_id?: string;
  scripts: string[];
  tags: string[];
  custom: Record<string, any>;
  native?: Record<string, any>;
  bundling?: Record<string, any>;
  opengraph: boolean;
  allow_debug: boolean;
  /** Keeps the route out of conversion tracking. */
  conversion_opt_out?: boolean;
  /** Link preview shown to link-preview crawlers while `opengraph` is on. Required then. */
  og_title?: string;
  og_description?: string;
  /** An https address. */
  og_image_url?: string;
}

/** The properties a request can set; the API sets the others. */
export type RoutePropertiesInput = Partial<Omit<RouteProperties, 'route_id' | 'domain_id' | 'owner_id' | 'creator_id'>>;

export interface RouteDto {
  id?: string;
  switch: string;
  link: string;
  dest: string;
  dest_format: string;
  code: number;
  ttl: number;
  status: string;
  terminal: string;
  policy?: RoutingPolicy;
  domain_id?: string;
  domain?: DomainDto;
  conditions?: ConditionRouteDto[];  // Conditional routes for master/child pattern
  properties?: RouteProperties;
  /** Served as blocked: the workspace Owner's plan allows fewer routes. */
  suspended_by_plan?: boolean;
  /** Blocked by a system administrator; only an administrator can lift it. */
  admin_blocked?: boolean;
  /** Why the route's own status is Blocked: the threat type of a safety check. */
  block_reason?: string;
}

/** What can be changed on a route. The API refuses any other field. */
export interface UpdateRouteDto {
  dest?: string;
  dest_format?: string;
  code?: number;
  conditions?: ConditionRouteDto[];
  properties?: RoutePropertiesInput;
}

export interface CreateRouteDto extends UpdateRouteDto {
  switch?: string;
  link?: string;
  domain_id?: string;
}

/** Order of the route list: newest first, oldest first, or by link A to Z. */
export type RouteSort = 'created_desc' | 'created_asc' | 'link_asc';

export interface PaginatedResponse<T> {
  data: T[];
  pagination: {
    page: number;
    page_size: number;
    total_count: number;
    total_pages: number;
  };
}

export interface ClickAnalytics {
  total_clicks: number;
  unique_clicks: number;
  clicks_by_date: Array<{
    date: string;
    clicks: number;
  }>;
  clicks_by_country: Array<{
    country: string;
    clicks: number;
  }>;
  clicks_by_device: Array<{
    device: string;
    type?: DeviceType;
    clicks: number;
  }>;
  clicks_by_browser: Array<{
    browser: string;
    clicks: number;
  }>;
}

export interface ClickStreamEvent {
  id: string;
  owner_id: string;
  creator_id: string;
  route_id: string;
  route_name?: string | null;
  route_domain_name?: string | null;
  workspace_id: string;
  created: string;
  dest: string;
  ip: string;
  continent: string | null;
  country: string | null;
  location: string | null;
  os_family: string | null;
  os_version: string | null;
  user_agent_family: string | null;
  user_agent_version: string | null;
  device_brand: string | null;
  device_family: string | null;
  device_model: string | null;
  session_first: string;
  session_clicks: number;
  is_unique: boolean;
  is_bot: boolean;
}

export interface ClickStreamStats {
  total_clicks: number;
  unique_clicks: number;
  bot_clicks: number;
  top_countries: Array<{
    country: string;
    count: number;
  }>;
  top_devices: Array<{
    device: string;
    count: number;
  }>;
  click_trends: Array<{
    date: string;
    clicks: number;
  }>;
}

// Statistics DTOs (from materialized views)
// Using snake_case to match API response
export interface DailyStatsDto {
  date: string;
  total_clicks: number;
  unique_clicks: number;
  bot_clicks: number;
  human_clicks: number;
  unique_ips: number;
}

export interface HourlyStatsDto {
  hour: string;
  total_clicks: number;
  unique_clicks: number;
  bot_clicks: number;
  human_clicks: number;
  unique_ips: number;
}

export interface GeographicStatsDto {
  continent?: string;
  country: string;
  location?: string;
  total_clicks: number;
  unique_clicks: number;
  unique_ips: number;
}

export interface DeviceStatsDto {
  device_family: string;
  os_family: string;
  total_clicks: number;
  unique_clicks: number;
}

export interface BrowserStatsDto {
  user_agent_family: string;
  user_agent_version?: string;
  total_clicks: number;
  unique_clicks: number;
}

export interface RoutePerformanceDto {
  route_id: string;
  route_name?: string | null;
  route_domain_name?: string | null;
  total_clicks: number;
  unique_visitors: number;
  bot_clicks: number;
  human_clicks: number;
  countries_reached: number;
  device_types: number;
}

export interface TopDestinationDto {
  dest: string;
  total_clicks: number;
  unique_visitors: number;
}

export interface TrafficTypeStatsDto {
  is_bot: boolean;
  total_clicks: number;
  unique_ips: number;
}

/** Totals of a whole period. `unique_clicks` are sessions; `visitors` are distinct IPs over the period. */
export interface SummaryStatsDto {
  total_clicks: number;
  unique_clicks: number;
  bot_clicks: number;
  human_clicks: number;
  visitors: number;
}

/** Clicks in one hour (0-23) of one weekday (1 = Monday), in the asked time zone. */
export interface ActivityCellDto {
  weekday: number;
  hour: number;
  total_clicks: number;
  unique_clicks: number;
}

/** A traffic source: `app:<slug>` (in-app browser), `_direct`, or a referrer host. */
export interface SourceStatsDto {
  source: string;
  total_clicks: number;
  unique_clicks: number;
  unique_ips: number;
}

export interface SourcesStatsDto {
  sources: SourceStatsDto[];
  /** Clicks with a recorded source, listed or not. */
  recorded_clicks: number;
  /** Clicks made before sources were recorded. */
  not_recorded: number;
  /** First day any source was recorded (YYYY-MM-DD). */
  recorded_since: string | null;
}

/** A variant: the key of the conditional rule that served the click, or `_default`. */
export interface VariantStatsDto {
  variant: string;
  total_clicks: number;
  unique_clicks: number;
  unique_ips: number;
}

export interface VariantsStatsDto {
  variants: VariantStatsDto[];
  /** Clicks made while the route had no conditional routing. */
  no_variant: number;
  /** Clicks made before variants were recorded. */
  not_recorded: number;
  recorded_since: string | null;
}

/** Workspace, route and period filters of the click statistics. */
export interface StatsPeriodParams {
  route_id?: string;
  workspace_id?: string;
  from?: string;
  to?: string;
}

// QR Code Settings Types
export interface QrCodeSettingsDto {
  dot_style: string;
  fg_color: string;
  bg_color: string;
  size: number;
  center_image_url?: string;
}

/** Fields named as the API's PresignedUrlDto sends them. */
export interface PresignedUrlResponseDto {
  url: string;
  expires_at: string;
}

// Route Search Types (Elasticsearch)
export interface RouteSearchResult {
  id: string;
  link: string;
  switch: string;
  dest?: string;
  domain_name?: string;
  status: string;
  owner_id?: string;
  workspace_id?: string;
}

export interface SearchPaginatedResponse<T> {
  data: T[];
  pagination: {
    page: number;
    page_size: number;
    total_count: number;
    total_pages: number;
  };
}

// Domain Types
export type DomainVerificationStatus = 'Pending' | 'Verified' | 'Failed';

export interface DomainDto {
  id: string;
  name: string;
  owner_id: string;
  verification_status: DomainVerificationStatus;
  verification_reason: string;
  last_verification_check?: string;
  next_verification_check?: string;
  is_shared?: boolean;
  /** Value for the domain's TXT challenge record; absent for shared domains. */
  txt_challenge_value?: string;
  /** The owner's plan allows fewer domains: its links are served as blocked. */
  suspended_by_plan?: boolean;
}

export interface DnsConfigDto {
  txt_record_name: string;
  allowed_ipv4: string[];
  allowed_ipv6: string[];
}

export interface CreateDomainDto {
  name: string;
}

export interface UpdateDomainDto {
  name: string;
}

export interface CustomPagesDto {
  domain_name: string;
  custom_index_url?: string;
  custom_not_found_url?: string;
}

export interface UpdateCustomPagesDto {
  custom_index_url?: string | null;
  custom_not_found_url?: string | null;
}

// Certificate Types
export interface CertificateDto {
  id: string;
  key: string;
  cert: string;
  ocsp_resp?: string;
  owner_id: string;
  domain_id: string;
  domain?: DomainDto;
}

export interface DomainSummaryDto {
  id: string;
  name: string;
  verification_status: string;
}

// Count and short sample of the current user's not-yet-verified domains,
// maintained server-side instead of fetched-and-filtered client-side.
export interface DomainAttentionDto {
  unverified_count: number;
  domains: DomainSummaryDto[];
}

// Conversion Types
export type ConversionStatus = 'Draft' | 'Activating' | 'Active' | 'Paused' | 'Archived';
export type CountingMode = 'OncePerClick' | 'Every';

export interface ConversionStepDto {
  key: string;
  name: string;
  /** Decimal string. */
  default_value?: string;
}

export interface ConversionInputDto {
  name: string;
  currency: string;
  window_days: number;
  counting: CountingMode;
  domain_id?: string | null;
  allowed_origins: string[];
  server_values_only: boolean;
  /** The last one is the conversion. */
  steps: ConversionStepDto[];
  /** Missing or null covers the whole workspace. */
  route_ids?: string[] | null;
}

export interface ConversionDto extends ConversionInputDto {
  id: string;
  workspace_id: string;
  status: ConversionStatus;
  /** The workspace Owner's plan lacks conversions: acts as paused, status kept. */
  suspended_by_plan?: boolean;
  version: number;
  public_key: string;
  archived_steps: ConversionStepDto[];
  created_at: string;
  updated_at: string;
}

/** Only returned when a secret key is created or rotated. */
export interface ConversionWithSecretDto extends ConversionDto {
  secret_key: string;
}

/** A key of the public API. The key itself is only in the answer that made it. */
export interface ApiKeyDto {
  id: string;
  workspace_id: string;
  name: string;
  /** The key's first characters. */
  prefix: string;
  can_write: boolean;
  /** Who created it. */
  user_id: string;
  creator_email?: string | null;
  creator_name?: string | null;
  created_at: string;
  expires_at?: string | null;
  /** Approximate. */
  last_used_at?: string | null;
  /** After a rotation: until when the key from before it works. */
  previous_works_until?: string | null;
}

/** Only returned when a key is created or rotated. */
export interface ApiKeyWithSecretDto extends ApiKeyDto {
  key: string;
}

export interface CreateApiKeyDto {
  name: string;
  can_write: boolean;
  expires_at?: string;
}

export interface ConversionDomainDto {
  id: string;
  name: string;
  is_shared: boolean;
  verified: boolean;
}

export interface ConversionLogItem {
  id: string;
  kind: 'event' | 'refund';
  status: string;
  reason: string;
  field: string;
  source: string;
  test: boolean;
  step: string;
  event_id: string;
  external_id: string;
  refund_id: string;
  click_id: string;
  route_id: string;
  value?: string | null;
  applied?: string | null;
  currency: string;
  occurred_at: string;
  received_at: string;
}

// Conversion statistics. Days are UTC dates (YYYY-MM-DD); money is a decimal
// string, never added across currencies.
export type ConversionStatsKind =
  | 'summary' | 'timeseries' | 'funnel' | 'time-to-convert'
  | 'routes' | 'geographic' | 'devices' | 'browsers' | 'sources' | 'variants';

export interface ConversionStatsParams {
  from?: string;
  to?: string;
  route_id?: string;
  country?: string;
  device?: string;
  browser?: string;
}

export interface CurrencyFigures {
  currency: string;
  conversions: number;
  net_revenue: string;
  average_value: string | null;
  revenue_per_click: string | null;
}

export interface ConversionFigures {
  conversions: number;
  clicks: number;
  converting_clicks: number;
  /** Null without trackable clicks. */
  rate: number | null;
  currencies: CurrencyFigures[];
  /** Null when a segment filter is set. */
  unattributed: number | null;
}

export interface ConversionSummary {
  current: ConversionFigures;
  previous: ConversionFigures;
  /** Click dates from this one on can still change. */
  incomplete_from: string;
}

export interface ConversionDay {
  date: string;
  conversions: number;
  revenue: Record<string, string>;
  clicks: number;
  converting_clicks: number;
  rate: number | null;
  incomplete: boolean;
}

export interface ConversionTimeseries {
  days: ConversionDay[];
  incomplete_from: string;
}

export interface FunnelStage {
  /** Empty for the trackable clicks stage. */
  step: string;
  clicks: number;
  observed: number;
  completion: number | null;
  median_ms: number | null;
  timed_clicks: number;
}

export interface ConversionFunnel {
  stages: FunnelStage[];
}

export interface TimeToConvertBucket {
  bucket: string;
  clicks: number;
}

export interface BreakdownRow {
  key: string;
  /** Null for sources, which clicks do not have. */
  clicks: number | null;
  converting_clicks: number;
  conversions: number;
  rate: number | null;
  revenue: Record<string, string>;
}

export interface ConversionStatsByKind {
  summary: ConversionSummary;
  timeseries: ConversionTimeseries;
  funnel: ConversionFunnel;
  'time-to-convert': TimeToConvertBucket[];
  routes: BreakdownRow[];
  geographic: BreakdownRow[];
  devices: BreakdownRow[];
  browsers: BreakdownRow[];
  sources: BreakdownRow[];
  variants: BreakdownRow[];
}

export interface ConversionSummaryItem {
  conversion: { id: string; name: string; status: ConversionStatus; currency: string };
  summary: ConversionSummary;
}

export interface WorkspaceConversionSummary {
  current: { conversions: number; revenue: Record<string, string> };
  previous: { conversions: number; revenue: Record<string, string> };
  items: ConversionSummaryItem[];
}

export interface ConversionLog {
  items: ConversionLogItem[];
  has_more: boolean;
}

// Plan Types
export interface PlanPriceDto {
  amount_cents: number;
  currency: string;
  interval: 'month' | 'year';
}

export interface PlanDto {
  id: string;
  key: string;
  name: string;
  price?: PlanPriceDto | null;
  is_default: boolean;
  entitlements: EntitlementValues;
}

export interface EntitlementsDto {
  plan_key: string;
  /** Every key, after grants. */
  values: Record<EntitlementKey, EntitlementValue>;
}

export interface ResourceUsageDto {
  used: number;
  suspended: number;
}

/** An owner's clicks this calendar month (UTC). */
export interface ClickUsageDto {
  /** null when the click count is unavailable. */
  used: number | null;
  resets_at: string;
}

/** The caller's subscription, as last synced from the billing provider. */
export interface SubscriptionSummaryDto {
  /** The provider's status: active, trialing, past_due, canceled, unpaid, ... */
  status: string;
  /** The plan its product is linked to. */
  plan_key: string | null;
  /** Whether it currently gives the plan (active, trialing or past due). */
  gives_access: boolean;
  current_period_end: string | null;
  /** Cancelled: it ends at currentPeriodEnd instead of renewing. */
  cancel_at_period_end: boolean;
}

/** Paid plans. `enabled` is false where billing is not set up (e.g. self-hosted). */
export interface BillingDto {
  enabled: boolean;
  /** Plan keys a checkout can be started for. */
  purchasable: string[];
  subscription: SubscriptionSummaryDto | null;
}

/** The caller's own plan. */
export interface PlanSummaryDto {
  plan: PlanDto;
  entitlements: EntitlementsDto;
  usage: Partial<Record<EntitlementKey, ResourceUsageDto>>;
  click_usage: ClickUsageDto;
  /** Absent from APIs older than billing; treat as disabled. */
  billing?: BillingDto;
}

/** What applies inside a workspace: its Owner's entitlements. */
export interface WorkspaceEntitlementsDto {
  workspace_id: string;
  entitlements: EntitlementsDto;
  suspended: boolean;
  member_usage: ResourceUsageDto;
  /** The Owner's routes across all their workspaces. */
  route_usage: ResourceUsageDto;
  /** The Owner's clicks this month. */
  click_usage: ClickUsageDto;
}

// Workspace Types
export interface WorkspaceDto {
  id: string;
  name: string;
  description: string;
  workspace_type: string;  // "System" or "User"
  is_system: boolean;
  created_at?: string;
  updated_at?: string;
  member_count?: number;
  route_count?: number;
  /** The current user's role in this workspace ("Owner", "Admin", or "Member") */
  user_role?: string;
  /** The Owner's plan allows fewer workspaces: read-only. */
  suspended_by_plan?: boolean;
  /** The current user's own membership is suspended by the Owner's plan. */
  membership_suspended?: boolean;
}

export interface BlockedRouteSummaryDto {
  id: string;
  link: string;
}

// Lightweight workspace counters, maintained incrementally server-side -
// replaces fetching the full route list just to derive these.
export interface WorkspaceStatsDto {
  workspace_id: string;
  route_count: number;
  active_route_count: number;
  blocked_route_count: number;
  member_count: number;
  blocked_routes: BlockedRouteSummaryDto[];
  updated_at?: string;
}

export interface UserWorkspaceDto {
  id: string;
  user_id: string;
  workspace_id: string;
  role: string;
  is_owner: boolean;
  is_admin: boolean;
  joined_at?: string;
  email?: string;
  name?: string;
  /** The Owner's plan allows fewer members: no access until restored. */
  suspended_by_plan?: boolean;
}

export interface CreateWorkspaceDto {
  name: string;
  description: string;
}

export interface UpdateWorkspaceDto {
  name?: string;
  description?: string;
}

export interface InitializationResponse {
  workspace: WorkspaceDto | null;
  user_settings: any | null;
  message: string;
}

export interface InitializationStatusResponse {
  needs_initialization: boolean;
  has_workspaces: boolean;
  has_domains: boolean;
  has_user_settings: boolean;
}

// User search (invite typeahead)
export interface UserSearchResultDto {
  id: string;
  email: string;
  name?: string;
}

// Workspace invitation types
export interface InvitationDto {
  id: string;
  workspace_id: string;
  invited_email: string;
  role: string;
  invited_by: string;
  status: string;
  expires_at: string;
  created_at: string;
}

export interface InvitationPreviewDto {
  workspace_name: string;
  inviter_name: string;
  role: string;
  invited_email: string;
  status: string;
}

// Notification center types
export interface NotificationDto {
  id: string;
  type: string;
  payload: Record<string, any>;
  /** Rendered from the notification's in_app template. Absent for notifications created before templating existed. */
  rendered_text?: string;
  status: 'Unread' | 'Read' | 'Actioned';
  created_at: string;
  read_at?: string;
}

// Helper function to simulate API delay
const delay = (ms: number) => new Promise(resolve => setTimeout(resolve, ms));

// API Methods
export const apiService = {
  // Routes API
  routes: {
    /**
     * `ids` limits the list to those routes; the API takes at most 100.
     * `sort` defaults to newest first on the server.
     */
    list: async (params?: { page?: number; page_size?: number; search?: string; status?: string; workspace_id?: string; ids?: string[]; sort?: RouteSort }): Promise<PaginatedResponse<RouteDto>> => {
      if (useMockData) {
        await delay(500); // Simulate network delay
        const page = params?.page || 1;
        const pageSize = params?.page_size || 20;
        const start = (page - 1) * pageSize;
        const end = start + pageSize;
        const paginatedRoutes = mockRoutes.slice(start, end);

        return {
          data: paginatedRoutes,
          pagination: {
            page,
            page_size: pageSize,
            total_count: mockRoutes.length,
            total_pages: Math.ceil(mockRoutes.length / pageSize),
          },
        };
      }
      const { ids, ...rest } = params ?? {};
      const response = await routerApi.get('/routes', { params: ids ? { ...rest, ids: ids.join(',') } : rest });
      return response.data;
    },

    get: async (id: string) => {
      const response = await routerApi.get(`/routes/${id}`);
      return response.data;
    },

    // POST /routes responds 201 with the created RouteDto (api crate, render_created).
    create: async (route: CreateRouteDto): Promise<RouteDto> => {
      const response = await routerApi.post('/routes', route);
      return response.data;
    },

    update: async (id: string, route: UpdateRouteDto) => {
      const response = await routerApi.put(`/routes/${id}`, route);
      return response.data;
    },

    delete: async (id: string) => {
      const response = await routerApi.delete(`/routes/${id}`);
      return response.data;
    },

    bulkCreate: async (routes: Partial<RouteDto>[]) => {
      const response = await routerApi.post('/routes/bulk', routes);
      return response.data;
    },

    bulkUpdate: async (routes: Partial<RouteDto>[]) => {
      const response = await routerApi.put('/routes/bulk', routes);
      return response.data;
    },

    bulkDelete: async (routeIds: string[]) => {
      const response = await routerApi.delete('/routes/bulk', { data: routeIds });
      return response.data;
    },

    suggestLink: async (domainId: string): Promise<{ link: string }> => {
      const response = await routerApi.get('/routes/suggest-link', { params: { domain_id: domainId } });
      return response.data;
    },

    search: async (params: { q: string; page?: number; page_size?: number; workspace_id?: string }): Promise<SearchPaginatedResponse<RouteSearchResult>> => {
      const response = await routerApi.get('/routes/search', { params });
      return response.data;
    },

    reindex: async (): Promise<{ message: string; count: number }> => {
      const response = await routerApi.post('/routes/search/reindex');
      return response.data;
    },

    // QR Code Settings API
    qr: {
      getSettings: async (routeId: string): Promise<QrCodeSettingsDto> => {
        const response = await routerApi.get(`/routes/${routeId}/qr/settings`);
        return response.data;
      },

      updateSettings: async (routeId: string, settings: QrCodeSettingsDto): Promise<QrCodeSettingsDto> => {
        const response = await routerApi.put(`/routes/${routeId}/qr/settings`, settings);
        return response.data;
      },

      getUploadUrl: async (routeId: string): Promise<PresignedUrlResponseDto> => {
        const response = await routerApi.post(`/routes/${routeId}/qr/upload-url`);
        return response.data;
      },

      getLogoUploadUrl: async (routeId: string, extension: string): Promise<PresignedUrlResponseDto> => {
        const response = await routerApi.post(`/routes/${routeId}/qr/logo-upload-url`, null, { params: { extension } });
        return response.data;
      },
    },
  },

  // Analytics API
  analytics: {
    getOverview: async (dateRange?: { start: string; end: string }): Promise<ClickAnalytics> => {
      if (useMockData) {
        await delay(800); // Simulate network delay
        return mockAnalytics;
      }
      const response = await aggregatorApi.get('/analytics/overview', {
        params: dateRange,
      });
      const data = response.data as ClickAnalytics;
      if (data.clicks_by_country?.length) {
        data.clicks_by_country = data.clicks_by_country.map((c: { country: string; clicks: number }) => ({
          ...c,
          country: getCountryDisplayName(c.country) || c.country,
        }));
      }
      return data;
    },
    
    getRouteAnalytics: async (routeId: string, dateRange?: { start: string; end: string }) => {
      const response = await aggregatorApi.get(`/analytics/routes/${routeId}`, {
        params: dateRange,
      });
      return response.data;
    },
    
    getTopRoutes: async (limit = 10) => {
      if (useMockData) {
        await delay(600);
        return mockRoutes.slice(0, limit).map((route, index) => ({
          ...route,
          total_clicks: Math.floor(Math.random() * 5000) + 1000,
          unique_clicks: Math.floor(Math.random() * 3000) + 500,
        }));
      }
      const response = await aggregatorApi.get('/analytics/top-routes', {
        params: { limit },
      });
      return response.data;
    },
  },

  // User Settings API
  userSettings: {
    get: async (userId: string) => {
      if (useMockData) {
        await delay(400);
        return mockUserSettings;
      }
      const response = await routerApi.get(`/user-settings/${userId}`);
      return response.data;
    },

    update: async (userId: string, settings: any) => {
      const response = await routerApi.put(`/user-settings/${userId}`, settings);
      return response.data;
    },
  },

  // ClickStream API
  clickstream: {
    /**
     * Clicks per route over [from, to] for up to 100 routes of a workspace,
     * keyed by route id. Routes without clicks in the period are absent.
     */
    getRouteClicks: async (
      workspaceId: string,
      routeIds: string[],
      from: Date,
      to: Date
    ): Promise<Record<string, number>> => {
      if (routeIds.length === 0) return {};
      const day = (date: Date) => date.toISOString().slice(0, 10);
      const response = await routerApi.get('/stats/top-routes', {
        params: { workspace_id: workspaceId, route_ids: routeIds.join(','), from: day(from), to: day(to) },
      });
      const counts: Record<string, number> = {};
      for (const row of (response.data ?? []) as { route_id: string; clicks: number }[]) {
        counts[row.route_id] = row.clicks;
      }
      return counts;
    },

    getAll: async (params?: { route_id?: string; workspace_id?: string; from?: string; to?: string }): Promise<ClickStreamEvent[]> => {
      const response = await routerApi.get('/clickstream', { params });
      return response.data;
    },

    getStats: async (params?: { route_id?: string; workspace_id?: string; from?: string; to?: string }): Promise<ClickStreamStats> => {
      const response = await routerApi.get('/stats', { params });
      return response.data;
    },

    // Materialized view statistics endpoints
    getDailyStats: async (params?: { route_id?: string; workspace_id?: string; from?: string; to?: string }): Promise<DailyStatsDto[]> => {
      const response = await routerApi.get('/stats/daily', { params });
      return response.data;
    },

    getHourlyStats: async (params?: { route_id?: string; workspace_id?: string; from?: string; to?: string }): Promise<HourlyStatsDto[]> => {
      const response = await routerApi.get('/stats/hourly', { params });
      return response.data;
    },

    getGeographicStats: async (params?: { route_id?: string; workspace_id?: string; from?: string; to?: string }): Promise<GeographicStatsDto[]> => {
      const response = await routerApi.get('/stats/geographic', { params });
      return response.data;
    },

    getDeviceStats: async (params?: { route_id?: string; workspace_id?: string; from?: string; to?: string }): Promise<DeviceStatsDto[]> => {
      const response = await routerApi.get('/stats/devices', { params });
      return response.data;
    },

    getBrowserStats: async (params?: { route_id?: string; workspace_id?: string; from?: string; to?: string }): Promise<BrowserStatsDto[]> => {
      const response = await routerApi.get('/stats/browsers', { params });
      return response.data;
    },

    getRoutePerformance: async (params?: { workspace_id?: string; from?: string; to?: string; limit?: number }): Promise<RoutePerformanceDto[]> => {
      const response = await routerApi.get('/stats/route-performance', { params });
      return response.data;
    },

    getTopDestinations: async (params?: { route_id?: string; workspace_id?: string; from?: string; to?: string; limit?: number }): Promise<TopDestinationDto[]> => {
      const response = await routerApi.get('/stats/top-destinations', { params });
      return response.data;
    },

    getTrafficTypeStats: async (params?: { route_id?: string; workspace_id?: string; from?: string; to?: string }): Promise<TrafficTypeStatsDto[]> => {
      const response = await routerApi.get('/stats/traffic-types', { params });
      return response.data;
    },

    /** Period totals, with visitors counted once across the whole period. */
    getSummaryStats: async (params: StatsPeriodParams): Promise<SummaryStatsDto> => {
      const response = await routerApi.get('/stats/summary', { params });
      return response.data;
    },

    /** Clicks by weekday and hour in time zone `tz` (IANA). */
    getActivityStats: async (params: StatsPeriodParams & { tz: string }): Promise<ActivityCellDto[]> => {
      const response = await routerApi.get('/stats/activity', { params });
      return response.data;
    },

    getSourcesStats: async (params: StatsPeriodParams & { limit?: number }): Promise<SourcesStatsDto> => {
      const response = await routerApi.get('/stats/sources', { params });
      return response.data;
    },

    getVariantsStats: async (params: StatsPeriodParams): Promise<VariantsStatsDto> => {
      const response = await routerApi.get('/stats/variants', { params });
      return response.data;
    },
  },

  // Domains API
  domains: {
    list: async (params?: { page?: number; page_size?: number; search?: string }): Promise<PaginatedResponse<DomainDto>> => {
      const response = await routerApi.get('/domains', { params });
      return response.data;
    },

    get: async (id: string): Promise<DomainDto> => {
      const response = await routerApi.get(`/domains/${id}`);
      return response.data;
    },

    getByName: async (name: string): Promise<DomainDto> => {
      const response = await routerApi.get(`/domains/by-name/${name}`);
      return response.data;
    },

    getAttention: async (): Promise<DomainAttentionDto> => {
      const response = await routerApi.get('/domains/attention');
      return response.data;
    },

    create: async (domain: CreateDomainDto): Promise<DomainDto> => {
      const response = await routerApi.post('/domains', domain);
      return response.data;
    },

    update: async (id: string, domain: UpdateDomainDto): Promise<DomainDto> => {
      const response = await routerApi.put(`/domains/${id}`, domain);
      return response.data;
    },

    delete: async (id: string): Promise<void> => {
      const response = await routerApi.delete(`/domains/${id}`);
      return response.data;
    },

    /** Activating and active conversions that removing the domain would stop. */
    listConversions: async (id: string): Promise<ConversionDto[]> => {
      const response = await routerApi.get(`/domains/${id}/conversions`);
      return response.data;
    },

    triggerVerification: async (id: string): Promise<DomainDto> => {
      const response = await routerApi.post(`/domains/${id}/verify`);
      return response.data;
    },

    getDnsConfig: async (): Promise<DnsConfigDto> => {
      const response = await routerApi.get('/domains/dns-config');
      return response.data;
    },

    listShared: async (): Promise<DomainDto[]> => {
      const response = await routerApi.get('/domains/shared');
      return response.data;
    },

    // Custom Pages API
    getCustomPages: async (domainName: string): Promise<CustomPagesDto> => {
      const response = await routerApi.get(`/domains/${encodeURIComponent(domainName)}/custom-pages`);
      return response.data;
    },

    updateCustomPages: async (domainName: string, data: UpdateCustomPagesDto): Promise<CustomPagesDto> => {
      const response = await routerApi.put(`/domains/${encodeURIComponent(domainName)}/custom-pages`, data);
      return response.data;
    },

    deleteCustomPages: async (domainName: string): Promise<void> => {
      await routerApi.delete(`/domains/${encodeURIComponent(domainName)}/custom-pages`);
    },
  },

  // Keys of the public API
  apiKeys: {
    list: async (workspaceId: string): Promise<ApiKeyDto[]> => {
      if (useMockData) return [];
      const response = await routerApi.get(`/workspaces/${workspaceId}/api-keys`);
      return response.data.map((key: Omit<ApiKeyDto, 'workspace_id'>) => ({ ...key, workspace_id: workspaceId }));
    },

    create: async (workspaceId: string, input: CreateApiKeyDto): Promise<ApiKeyWithSecretDto> => {
      const response = await routerApi.post(`/workspaces/${workspaceId}/api-keys`, input);
      return { ...response.data, workspace_id: workspaceId };
    },

    rotate: async (workspaceId: string, id: string, stopOldNow: boolean): Promise<ApiKeyWithSecretDto> => {
      const response = await routerApi.post(`/workspaces/${workspaceId}/api-keys/${id}/rotate`, { stop_old_now: stopOldNow });
      return { ...response.data, workspace_id: workspaceId };
    },

    revoke: async (workspaceId: string, id: string): Promise<void> => {
      await routerApi.delete(`/workspaces/${workspaceId}/api-keys/${id}`);
    },
  },

  // Conversions API
  conversions: {
    list: async (workspaceId: string): Promise<ConversionDto[]> => {
      if (useMockData) return [];
      const response = await routerApi.get(`/workspaces/${workspaceId}/conversions`);
      return response.data;
    },

    get: async (workspaceId: string, id: string): Promise<ConversionDto> => {
      const response = await routerApi.get(`/workspaces/${workspaceId}/conversions/${id}`);
      return response.data;
    },

    create: async (workspaceId: string, input: ConversionInputDto): Promise<ConversionWithSecretDto> => {
      const response = await routerApi.post(`/workspaces/${workspaceId}/conversions`, input);
      return response.data;
    },

    update: async (workspaceId: string, id: string, version: number, input: ConversionInputDto): Promise<ConversionDto> => {
      const response = await routerApi.put(`/workspaces/${workspaceId}/conversions/${id}`, { ...input, version });
      return response.data;
    },

    changeStatus: async (workspaceId: string, id: string, action: 'activate' | 'pause' | 'archive'): Promise<ConversionDto> => {
      const response = await routerApi.post(`/workspaces/${workspaceId}/conversions/${id}/${action}`);
      return response.data;
    },

    rotateSecret: async (workspaceId: string, id: string): Promise<ConversionWithSecretDto> => {
      const response = await routerApi.post(`/workspaces/${workspaceId}/conversions/${id}/rotate-secret`);
      return response.data;
    },

    domains: async (workspaceId: string): Promise<ConversionDomainDto[]> => {
      const response = await routerApi.get(`/workspaces/${workspaceId}/conversions/domains`);
      return response.data;
    },

    events: async (workspaceId: string, id: string, limit: number, offset: number): Promise<ConversionLog> => {
      const response = await routerApi.get(`/workspaces/${workspaceId}/conversions/${id}/events`, {
        params: { limit, offset },
      });
      return response.data;
    },

    stats: async <K extends ConversionStatsKind>(
      workspaceId: string,
      id: string,
      kind: K,
      params: ConversionStatsParams
    ): Promise<ConversionStatsByKind[K]> => {
      const response = await routerApi.get(`/workspaces/${workspaceId}/conversions/${id}/stats/${kind}`, { params });
      return response.data;
    },

    workspaceSummary: async (workspaceId: string, params: { from?: string; to?: string }): Promise<WorkspaceConversionSummary> => {
      const response = await routerApi.get(`/workspaces/${workspaceId}/conversions/stats/summary`, { params });
      return response.data;
    },

    routeSummary: async (workspaceId: string, routeId: string, params: { from?: string; to?: string }): Promise<ConversionSummaryItem[]> => {
      const response = await routerApi.get(`/workspaces/${workspaceId}/conversions/routes/${routeId}/summary`, { params });
      return response.data;
    },

    /** Sent like a page would, so it goes to the short domain without the user's token. */
    sendTestEvent: async (domain: string, publicKey: string, step: string): Promise<void> => {
      await axios.post(
        `https://${domain}/.well-known/shortas/v1/events`,
        JSON.stringify({ key: publicKey, step, test: true }),
        { headers: { 'Content-Type': 'text/plain' }, timeout: 10000 }
      );
    },
  },

  // Certificates API
  certificates: {
    list: async (params?: { page?: number; page_size?: number; search?: string; domain_id?: string }): Promise<PaginatedResponse<CertificateDto>> => {
      const response = await routerApi.get('/certificates', { params });
      return response.data;
    },

    create: async (certificate: Partial<CertificateDto>): Promise<CertificateDto> => {
      const response = await routerApi.post('/certificates', certificate);
      return response.data;
    },

    update: async (id: string, certificate: Partial<CertificateDto>): Promise<CertificateDto> => {
      const response = await routerApi.put(`/certificates/${id}`, certificate);
      return response.data;
    },

    delete: async (id: string): Promise<void> => {
      const response = await routerApi.delete(`/certificates/${id}`);
      return response.data;
    },
  },

  billing: {
    /** Start a checkout for `plan`; returns the URL to send the user to. */
    checkout: async (plan: string): Promise<string> => {
      const response = await routerApi.post('/billing/checkout', { plan });
      return response.data.url;
    },
    /** Open the billing provider's customer portal; returns its URL. */
    portal: async (): Promise<string> => {
      const response = await routerApi.post('/billing/portal');
      return response.data.url;
    },
  },

  // Workspaces API
  plans: {
    /**
     * The caller's plan, entitlements, usage and billing state. `sync` first
     * re-reads the subscription from the billing provider (after checkout).
     */
    mine: async (options?: { sync?: boolean }): Promise<PlanSummaryDto> => {
      const response = await routerApi.get('/user/plan', options?.sync ? { params: { sync: 1 } } : undefined);
      return response.data;
    },
    /** The workspace Owner's entitlements. */
    forWorkspace: async (workspaceId: string): Promise<WorkspaceEntitlementsDto> => {
      const response = await routerApi.get(`/workspaces/${workspaceId}/entitlements`);
      return response.data;
    },
    /** Make suspended `id` active in place of active `withId`. */
    swapRoute: async (id: string, withId: string): Promise<void> => {
      await routerApi.post(`/routes/${id}/swap`, { with: withId });
    },
    swapDomain: async (id: string, withId: string): Promise<void> => {
      await routerApi.post(`/domains/${id}/swap`, { with: withId });
    },
    swapWorkspace: async (id: string, withId: string): Promise<void> => {
      await routerApi.post(`/workspaces/${id}/swap`, { with: withId });
    },
    swapMember: async (workspaceId: string, userId: string, withUserId: string): Promise<void> => {
      await routerApi.post(`/workspaces/${workspaceId}/members/${encodeURIComponent(userId)}/swap`, { with: withUserId });
    },
  },

  workspaces: {
    list: async (): Promise<WorkspaceDto[]> => {
      const response = await routerApi.get('/workspaces');
      return response.data;
    },

    get: async (id: string): Promise<WorkspaceDto> => {
      const response = await routerApi.get(`/workspaces/${id}`);
      return response.data;
    },

    getStats: async (id: string): Promise<WorkspaceStatsDto> => {
      const response = await routerApi.get(`/workspaces/${id}/stats`);
      return response.data;
    },

    create: async (workspace: CreateWorkspaceDto): Promise<WorkspaceDto> => {
      const response = await routerApi.post('/workspaces', workspace);
      return response.data;
    },

    update: async (id: string, workspace: UpdateWorkspaceDto): Promise<WorkspaceDto> => {
      const response = await routerApi.put(`/workspaces/${id}`, workspace);
      return response.data;
    },

    delete: async (id: string): Promise<void> => {
      await routerApi.delete(`/workspaces/${id}`);
    },

    getMembers: async (id: string): Promise<UserWorkspaceDto[]> => {
      const response = await routerApi.get(`/workspaces/${id}/members`);
      return response.data;
    },

    addMember: async (id: string, userId: string, role: string = 'Member'): Promise<void> => {
      await routerApi.post(`/workspaces/${id}/members`, { user_id: userId, role });
    },

    removeMember: async (id: string, userId: string): Promise<void> => {
      await routerApi.delete(`/workspaces/${id}/members/${userId}`);
    },

    updateMemberRole: async (id: string, userId: string, role: string): Promise<void> => {
      await routerApi.put(`/workspaces/${id}/members/${userId}`, { role });
    },
  },

  // User directory search (invite typeahead)
  users: {
    search: async (query: string): Promise<UserSearchResultDto[]> => {
      if (query.trim().length < 2) return [];
      const response = await routerApi.get('/users/search', { params: { q: query.trim() } });
      return response.data;
    },
  },

  // Workspace invitations
  invitations: {
    create: async (workspaceId: string, email: string, role: string): Promise<InvitationDto> => {
      const response = await routerApi.post(`/workspaces/${workspaceId}/invitations`, { email, role });
      return response.data;
    },

    listPending: async (workspaceId: string): Promise<InvitationDto[]> => {
      const response = await routerApi.get(`/workspaces/${workspaceId}/invitations`);
      return response.data;
    },

    revoke: async (workspaceId: string, invitationId: string): Promise<void> => {
      await routerApi.delete(`/workspaces/${workspaceId}/invitations/${invitationId}`);
    },

    previewByToken: async (token: string): Promise<InvitationPreviewDto> => {
      const response = await publicApi.get(`/invitations/by-token/${token}`);
      return response.data;
    },

    accept: async (invitationId: string): Promise<void> => {
      await routerApi.post(`/invitations/${invitationId}/accept`);
    },

    decline: async (invitationId: string): Promise<void> => {
      await routerApi.post(`/invitations/${invitationId}/decline`);
    },

    acceptByToken: async (token: string): Promise<void> => {
      await routerApi.post(`/invitations/by-token/${token}/accept`);
    },
  },

  // Notification center
  notifications: {
    list: async (): Promise<NotificationDto[]> => {
      const response = await routerApi.get('/notifications');
      return response.data;
    },

    markRead: async (id: string): Promise<void> => {
      await routerApi.post(`/notifications/${id}/read`);
    },
  },

  // User initialization
  user: {
    /** The one call a suspended account may still make. */
    me: async (): Promise<CurrentUser> => {
      if (useMockData) {
        return { id: 'mock-user', is_admin: false, is_blocked: false };
      }
      const response = await routerApi.get('/user/me');
      return response.data;
    },

    /** Accept the Terms; 409 if `version` is no longer the current one. */
    acceptTerms: async (version: string): Promise<void> => {
      await routerApi.post('/user/terms-acceptance', { version });
    },

    initialize: async (): Promise<InitializationResponse> => {
      if (useMockData) {
        await delay(500);
        return {
          workspace: {
            id: '00000000-0000-0000-0000-000000000000',
            name: 'My Workspace',
            description: 'Default workspace for organizing your routes',
            workspace_type: 'User',
            is_system: false,
            created_at: new Date().toISOString(),
            updated_at: new Date().toISOString(),
            member_count: 1,
          },
          user_settings: mockUserSettings,
          message: 'User initialization completed successfully',
        };
      }
      const response = await routerApi.post('/user/initialize');
      return response.data;
    },

    getInitializationStatus: async (): Promise<InitializationStatusResponse> => {
      if (useMockData) {
        await delay(300);
        return {
          needs_initialization: false,
          has_workspaces: true,
          has_domains: true,
          has_user_settings: true,
        };
      }
      const response = await routerApi.get('/user/initialization-status');
      return response.data;
    },
  },
};
