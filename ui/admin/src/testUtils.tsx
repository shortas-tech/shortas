import React from 'react';
import { render } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { AdminRoutes } from './App';
import {
  AdminDomainDetail,
  AdminPlan,
  AdminRoute,
  AdminUserDetail,
  AdminWorkspace,
  AuditEntry,
  Overview,
  PlanImpact,
  RouteSafety,
  UserPlan,
} from './api';

/** Renders the admin pages at `path`. */
export const renderAt = (path: string) =>
  render(
    <MemoryRouter initialEntries={[path]}>
      <AdminRoutes />
    </MemoryRouter>
  );

export const PLANS: AdminPlan[] = [
  {
    id: 'p-free',
    key: 'free',
    name: 'Free',
    price: null,
    is_default: true,
    entitlements: { routes: 50, monthly_clicks: 10000, mcp: false, api: false, conversions: false },
    updated_at: '2026-12-01T10:00:00.123456Z',
    users: 120,
    linked_to_payment: false,
  },
  {
    id: 'p-pro',
    key: 'pro',
    name: 'Pro',
    price: { amount_cents: 900, currency: 'EUR', interval: 'month' },
    is_default: false,
    entitlements: { routes: 1000, monthly_clicks: 100000, mcp: true, api: true, conversions: true },
    updated_at: '2026-12-02T10:00:00.654321Z',
    users: 15,
    linked_to_payment: true,
  },
];

const NONE = { routes: 0, domains: 0, workspaces: 0, members: 0, conversions: 0 };

export const impact = (over: Partial<PlanImpact> = {}): PlanImpact => ({
  users: 120,
  affected_users: 0,
  suspends: NONE,
  restores: NONE,
  routes_stopping: 0,
  routes_starting: 0,
  losing: { conversions: 0, mcp: 0, api: 0 },
  gaining: { conversions: 0, mcp: 0, api: 0 },
  ...over,
});

export const overview = (): Overview => ({
  users: 135,
  blocked_users: 2,
  users_by_plan: [
    { plan_id: 'p-free', key: 'free', name: 'Free', users: 120 },
    { plan_id: 'p-pro', key: 'pro', name: 'Pro', users: 15 },
  ],
  workspaces: 150,
  domains: 40,
  routes: { total: 1000, active: 964, safety: 4, admin: 2, plan: 30 },
  waiting_for_review: 3,
  generated_at: '2026-12-18T10:00:00Z',
});

export const userDetail = (over: Partial<AdminUserDetail> = {}): AdminUserDetail => ({
  id: 'u1',
  email: 'spammer@acme.com',
  name: 'Sam Spam',
  plan_id: 'p-free',
  plan_key: 'free',
  plan_name: 'Free',
  grants: [],
  created_at: '2026-11-01T00:00:00Z',
  is_admin: false,
  blocked_at: null,
  blocked_reason: null,
  blocked_by: null,
  owned_workspaces: 1,
  routes: 40,
  workspaces: [{ id: 'w1', name: 'Personal', type: 'personal', members: 1, routes: 40 }],
  ...over,
});

export const userPlan = (grants: UserPlan['grants'] = []): UserPlan => ({
  plan: PLANS[0],
  entitlements: { plan_key: 'free', values: { routes: 50, mcp: false, api: false, conversions: false } },
  grants,
  managed_by_billing: false,
});

export const route = (over: Partial<AdminRoute> = {}): AdminRoute => ({
  id: '11111111-1111-1111-1111-111111111111',
  link: 'spring',
  dest: 'https://shop.example/sale',
  domain_id: 'd1',
  domain: 'go.acme.com',
  status: 'active',
  safety_blocked: false,
  plan_suspended: false,
  threat: null,
  admin_blocked_at: null,
  admin_block_reason: null,
  admin_blocked_by: null,
  owner_blocked: false,
  workspace_id: 'w1',
  workspace: 'Personal',
  owner_id: 'u1',
  owner_email: 'spammer@acme.com',
  created_at: '2026-12-01T00:00:00Z',
  ...over,
});

export const MALWARE = { url: 'https://shop.example/a', threat: 'MALWARE' };

export const safety = (over: Partial<RouteSafety> = {}): RouteSafety => ({
  findings: [MALWARE],
  flagged_since: '2026-12-17T09:00:00Z',
  last_checked_at: '2026-12-18T09:00:00Z',
  cleared_at: null,
  waiting_since: '2026-12-17T09:00:00Z',
  decision: null,
  decided_findings: [],
  ...over,
});

/** A route blocked by a safety check that waits for a decision. */
export const flaggedRoute = (over: Partial<AdminRoute> = {}, evidence: Partial<RouteSafety> = {}): AdminRoute =>
  route({ status: 'safety', safety_blocked: true, threat: 'MALWARE', safety: safety(evidence), ...over });

export const entry = (over: Partial<AuditEntry> = {}): AuditEntry => ({
  id: 'a1',
  at: '2026-12-18T09:00:00Z',
  actor_id: 'admin-1',
  actor_email: 'alice@shortas.com',
  action: 'route.block',
  target_type: 'route',
  target_id: '11111111-1111-1111-1111-111111111111',
  target_label: 'https://go.acme.com/spring',
  before: { adminBlocked: false },
  after: { adminBlocked: true },
  reason: 'phishing',
  ...over,
});

export const page = <T,>(items: T[], nextCursor: string | null = null) => ({ items, next_cursor: nextCursor });

export const domain = (over: Partial<AdminDomainDetail> = {}): AdminDomainDetail => ({
  id: 'd1',
  name: 'go.acme.com',
  dns_status: 'verified',
  dns_reason: 'a_record_valid',
  last_check_at: '2026-12-18T09:00:00Z',
  next_check_at: new Date(Date.now() + 239_000).toISOString(),
  plan_suspended: false,
  owner_id: 'u1',
  owner_email: 'owner@acme.com',
  owner_blocked: false,
  routes: 12,
  created_at: '2026-12-01T00:00:00Z',
  certificate: { state: 'valid', expires_at: '2027-03-01T12:00:00Z' },
  records: {
    txt_name: '_shortas-domain-challenge.go.acme.com',
    txt_value: 'shortas-verify=0123',
    target_name: 'links.example.net',
    ipv4: ['203.0.113.7', '203.0.113.8'],
    ipv6: [],
  },
  ...over,
});

export const SHARED = domain({
  id: 'd-shared',
  name: 'shortas.space',
  dns_status: 'shared',
  dns_reason: null,
  last_check_at: null,
  next_check_at: null,
  owner_id: null,
  owner_email: null,
  records: null,
});

export const workspace = (over: Partial<AdminWorkspace> = {}): AdminWorkspace => ({
  id: 'w1',
  name: 'Marketing',
  type: 'User',
  owner_id: 'u1',
  owner_email: 'owner@acme.com',
  owner_blocked: false,
  members: 3,
  routes: 40,
  plan_suspended: false,
  created_at: '2026-12-01T00:00:00Z',
  ...over,
});
