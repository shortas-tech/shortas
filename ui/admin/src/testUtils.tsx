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
    isDefault: true,
    entitlements: { routes: 50, monthly_clicks: 10000, mcp: false, api: false, conversions: false },
    updatedAt: '2026-12-01T10:00:00.123456Z',
    users: 120,
    linkedToPayment: false,
  },
  {
    id: 'p-pro',
    key: 'pro',
    name: 'Pro',
    price: { amountCents: 900, currency: 'EUR', interval: 'month' },
    isDefault: false,
    entitlements: { routes: 1000, monthly_clicks: 100000, mcp: true, api: true, conversions: true },
    updatedAt: '2026-12-02T10:00:00.654321Z',
    users: 15,
    linkedToPayment: true,
  },
];

const NONE = { routes: 0, domains: 0, workspaces: 0, members: 0, conversions: 0 };

export const impact = (over: Partial<PlanImpact> = {}): PlanImpact => ({
  users: 120,
  affectedUsers: 0,
  suspends: NONE,
  restores: NONE,
  routesStopping: 0,
  routesStarting: 0,
  losing: { conversions: 0, mcp: 0, api: 0 },
  gaining: { conversions: 0, mcp: 0, api: 0 },
  ...over,
});

export const overview = (): Overview => ({
  users: 135,
  blockedUsers: 2,
  usersByPlan: [
    { planId: 'p-free', key: 'free', name: 'Free', users: 120 },
    { planId: 'p-pro', key: 'pro', name: 'Pro', users: 15 },
  ],
  workspaces: 150,
  domains: 40,
  routes: { total: 1000, active: 964, safety: 4, admin: 2, plan: 30 },
  waitingForReview: 3,
  generatedAt: '2026-12-18T10:00:00Z',
});

export const userDetail = (over: Partial<AdminUserDetail> = {}): AdminUserDetail => ({
  id: 'u1',
  email: 'spammer@acme.com',
  name: 'Sam Spam',
  planId: 'p-free',
  planKey: 'free',
  planName: 'Free',
  grants: [],
  createdAt: '2026-11-01T00:00:00Z',
  isAdmin: false,
  blockedAt: null,
  blockedReason: null,
  blockedBy: null,
  ownedWorkspaces: 1,
  routes: 40,
  workspaces: [{ id: 'w1', name: 'Personal', type: 'personal', members: 1, routes: 40 }],
  ...over,
});

export const userPlan = (grants: UserPlan['grants'] = []): UserPlan => ({
  plan: PLANS[0],
  entitlements: { planKey: 'free', values: { routes: 50, mcp: false, api: false, conversions: false } },
  grants,
  managedByBilling: false,
});

export const route = (over: Partial<AdminRoute> = {}): AdminRoute => ({
  id: '11111111-1111-1111-1111-111111111111',
  link: 'spring',
  dest: 'https://shop.example/sale',
  domainId: 'd1',
  domain: 'go.acme.com',
  status: 'active',
  safetyBlocked: false,
  planSuspended: false,
  threat: null,
  adminBlockedAt: null,
  adminBlockReason: null,
  adminBlockedBy: null,
  ownerBlocked: false,
  workspaceId: 'w1',
  workspace: 'Personal',
  ownerId: 'u1',
  ownerEmail: 'spammer@acme.com',
  createdAt: '2026-12-01T00:00:00Z',
  ...over,
});

export const MALWARE = { url: 'https://shop.example/a', threat: 'MALWARE' };

export const safety = (over: Partial<RouteSafety> = {}): RouteSafety => ({
  findings: [MALWARE],
  flaggedSince: '2026-12-17T09:00:00Z',
  lastCheckedAt: '2026-12-18T09:00:00Z',
  clearedAt: null,
  waitingSince: '2026-12-17T09:00:00Z',
  decision: null,
  decidedFindings: [],
  ...over,
});

/** A route blocked by a safety check that waits for a decision. */
export const flaggedRoute = (over: Partial<AdminRoute> = {}, evidence: Partial<RouteSafety> = {}): AdminRoute =>
  route({ status: 'safety', safetyBlocked: true, threat: 'MALWARE', safety: safety(evidence), ...over });

export const entry = (over: Partial<AuditEntry> = {}): AuditEntry => ({
  id: 'a1',
  at: '2026-12-18T09:00:00Z',
  actorId: 'admin-1',
  actorEmail: 'alice@shortas.com',
  action: 'route.block',
  targetType: 'route',
  targetId: '11111111-1111-1111-1111-111111111111',
  targetLabel: 'https://go.acme.com/spring',
  before: { adminBlocked: false },
  after: { adminBlocked: true },
  reason: 'phishing',
  ...over,
});

export const page = <T,>(items: T[], nextCursor: string | null = null) => ({ items, nextCursor });

export const domain = (over: Partial<AdminDomainDetail> = {}): AdminDomainDetail => ({
  id: 'd1',
  name: 'go.acme.com',
  dnsStatus: 'verified',
  dnsReason: 'a_record_valid',
  lastCheckAt: '2026-12-18T09:00:00Z',
  nextCheckAt: new Date(Date.now() + 239_000).toISOString(),
  planSuspended: false,
  ownerId: 'u1',
  ownerEmail: 'owner@acme.com',
  ownerBlocked: false,
  routes: 12,
  createdAt: '2026-12-01T00:00:00Z',
  certificate: { state: 'valid', expiresAt: '2027-03-01T12:00:00Z' },
  records: {
    txtName: '_shortas-domain-challenge.go.acme.com',
    txtValue: 'shortas-verify=0123',
    ipv4: ['203.0.113.7', '203.0.113.8'],
    ipv6: [],
  },
  ...over,
});

export const SHARED = domain({
  id: 'd-shared',
  name: 'shortas.space',
  dnsStatus: 'shared',
  dnsReason: null,
  lastCheckAt: null,
  nextCheckAt: null,
  ownerId: null,
  ownerEmail: null,
  records: null,
});

export const workspace = (over: Partial<AdminWorkspace> = {}): AdminWorkspace => ({
  id: 'w1',
  name: 'Marketing',
  type: 'User',
  ownerId: 'u1',
  ownerEmail: 'owner@acme.com',
  ownerBlocked: false,
  members: 3,
  routes: 40,
  planSuspended: false,
  createdAt: '2026-12-01T00:00:00Z',
  ...over,
});
