import { act, renderHook } from '@testing-library/react';
import { useAnalyticsPaused } from './useAnalyticsPaused';
import { UPGRADE_REQUIRED_EVENT } from '../utils/plans';

let mockState: any = {};
vi.mock('../contexts/WorkspaceContext', () => ({ useWorkspace: () => mockState }));

const workspace = (used: number | null, limit: number | null = 10_000) => ({
  currentWorkspaceId: 'ws1',
  entitlements: {
    entitlements: { values: { monthly_clicks: limit } },
    click_usage: { used, resets_at: '2027-01-01T00:00:00Z' },
  },
});

const refuse = (key: string, usage = 12_000) =>
  act(() => {
    window.dispatchEvent(new CustomEvent(UPGRADE_REQUIRED_EVENT, { detail: { key, value: 10_000, usage } }));
  });

describe('useAnalyticsPaused', () => {
  it('pauses when the Owner is over the limit, not at it', () => {
    mockState = workspace(10_001);
    expect(renderHook(() => useAnalyticsPaused()).result.current).toEqual({
      limit: 10_000, used: 10_001, resetsAt: '2027-01-01T00:00:00Z',
    });
    mockState = workspace(10_000);
    expect(renderHook(() => useAnalyticsPaused()).result.current).toBeNull();
    mockState = workspace(10 ** 9, null);
    expect(renderHook(() => useAnalyticsPaused()).result.current).toBeNull();
  });

  it('pauses when the API refuses analytics for the click limit', () => {
    mockState = { currentWorkspaceId: 'ws1', entitlements: null };
    const { result } = renderHook(() => useAnalyticsPaused());
    refuse('routes');
    expect(result.current).toBeNull();
    refuse('monthly_clicks');
    expect(result.current).toMatchObject({ limit: 10_000, used: 12_000 });
  });

  it('lets fresh entitlements within the limit, or another workspace, lift a refusal', () => {
    mockState = { currentWorkspaceId: 'ws1', entitlements: null };
    const { result, rerender } = renderHook(() => useAnalyticsPaused());
    refuse('monthly_clicks');
    expect(result.current).not.toBeNull();

    mockState = workspace(500, 20_000); // limit raised
    rerender();
    expect(result.current).toBeNull();

    refuse('monthly_clicks');
    mockState = { currentWorkspaceId: 'ws2', entitlements: null };
    rerender();
    expect(result.current).toBeNull();
  });
});
