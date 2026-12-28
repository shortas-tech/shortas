import { renderHook } from '@testing-library/react';
import { useEntitlement, useWorkspaceSuspended } from './useEntitlement';

let mockState: any = {};
vi.mock('../contexts/WorkspaceContext', () => ({ useWorkspace: () => mockState }));

const values = { conversions: false, custom_domains: 2, workspaces: 1, workspace_members: null };

describe('useEntitlement', () => {
  it('locks nothing before entitlements load', () => {
    mockState = { entitlements: null, plan: null };
    const { result } = renderHook(() => useEntitlement('conversions'));
    expect(result.current).toMatchObject({ loaded: false, locked: false });
  });

  it('reads workspace keys from the Owner and own keys from the user plan', () => {
    mockState = {
      entitlements: { entitlements: { values: { ...values, conversions: true } }, member_usage: { used: 7, suspended: 0 }, suspended: true },
      plan: { entitlements: { values }, usage: { custom_domains: { used: 2, suspended: 0 }, workspaces: { used: 0, suspended: 0 } } },
    };
    expect(renderHook(() => useEntitlement('conversions')).result.current.locked).toBe(false);
    expect(renderHook(() => useEntitlement('workspace_members')).result.current).toMatchObject({ locked: false, used: 7 });
    expect(renderHook(() => useEntitlement('custom_domains')).result.current).toMatchObject({ locked: true, used: 2, value: 2 });
    expect(renderHook(() => useEntitlement('workspaces')).result.current.locked).toBe(false);
    expect(renderHook(() => useWorkspaceSuspended()).result.current).toBe(true);
  });

  it('reads routes and monthly clicks from the workspace Owner', () => {
    const owner = { ...values, routes: 50, monthly_clicks: 10_000 };
    const workspace = (routes: number, clicks: number | null) => ({
      entitlements: { values: owner },
      member_usage: { used: 0, suspended: 0 },
      route_usage: { used: routes, suspended: 0 },
      click_usage: { used: clicks, resets_at: '2027-01-01T00:00:00Z' },
      suspended: false,
    });
    // The user's own plan would allow nothing: the Owner's counts.
    const plan = { entitlements: { values: { routes: 0, monthly_clicks: 0 } }, usage: {} };

    mockState = { entitlements: workspace(49, 10_000), plan };
    expect(renderHook(() => useEntitlement('routes')).result.current).toMatchObject({ locked: false, used: 49 });
    expect(renderHook(() => useEntitlement('monthly_clicks')).result.current).toMatchObject({ locked: false, used: 10_000 });

    mockState = { entitlements: workspace(50, 10_001), plan };
    expect(renderHook(() => useEntitlement('routes')).result.current).toMatchObject({ locked: true, hasRoom: false });
    expect(renderHook(() => useEntitlement('monthly_clicks')).result.current.locked).toBe(true);

    mockState = { entitlements: workspace(0, null), plan };
    expect(renderHook(() => useEntitlement('monthly_clicks')).result.current.locked).toBe(false);
  });
});
