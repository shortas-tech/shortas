import type { Mock } from 'vitest';
import { renderHook, waitFor, act } from '@testing-library/react';
import { WorkspaceProvider, useWorkspace } from './WorkspaceContext';
import { apiService, WorkspaceDto } from '../services/api';

vi.mock('../services/api', () => ({
  apiService: {
    workspaces: {
      list: vi.fn(),
    },
    plans: {
      mine: vi.fn(),
      forWorkspace: vi.fn(),
    },
  },
}));

const mockList = apiService.workspaces.list as Mock;
const mockMine = apiService.plans.mine as Mock;
const mockForWorkspace = apiService.plans.forWorkspace as Mock;

const values = (conversions: boolean) => ({
  plan_key: conversions ? 'pro' : 'free',
  values: { conversions, custom_domains: 1, workspaces: 1, workspace_members: 2 },
});

const STORAGE_KEY = 'shortas.currentWorkspaceId';

function workspace(id: string, overrides: Partial<WorkspaceDto> = {}): WorkspaceDto {
  return {
    id,
    name: `Workspace ${id}`,
    description: '',
    workspace_type: 'User',
    is_system: false,
    ...overrides,
  };
}

describe('WorkspaceContext', () => {
  beforeEach(() => {
    localStorage.clear();
    mockList.mockReset();
    mockMine.mockReset().mockRejectedValue(new Error('not loaded'));
    mockForWorkspace.mockReset().mockRejectedValue(new Error('not loaded'));
  });

  it('throws when useWorkspace is used outside a WorkspaceProvider', () => {
    const spy = vi.spyOn(console, 'error').mockImplementation(() => {});
    expect(() => renderHook(() => useWorkspace())).toThrow(/must be used within a WorkspaceProvider/);
    spy.mockRestore();
  });

  it('loads workspaces on mount and selects the first one when nothing is stored', async () => {
    mockList.mockResolvedValue([workspace('ws-1'), workspace('ws-2')]);

    const { result } = renderHook(() => useWorkspace(), { wrapper: WorkspaceProvider });

    expect(result.current.loading).toBe(true);

    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.workspaces).toHaveLength(2);
    expect(result.current.currentWorkspaceId).toBe('ws-1');
  });

  it('keeps the persisted selection when it is still a valid workspace', async () => {
    localStorage.setItem(STORAGE_KEY, 'ws-2');
    mockList.mockResolvedValue([workspace('ws-1'), workspace('ws-2')]);

    const { result } = renderHook(() => useWorkspace(), { wrapper: WorkspaceProvider });
    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.currentWorkspaceId).toBe('ws-2');
  });

  it('falls back to the first workspace when the persisted selection no longer exists', async () => {
    localStorage.setItem(STORAGE_KEY, 'deleted-workspace');
    mockList.mockResolvedValue([workspace('ws-1'), workspace('ws-2')]);

    const { result } = renderHook(() => useWorkspace(), { wrapper: WorkspaceProvider });
    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.currentWorkspaceId).toBe('ws-1');
  });

  it('sets currentWorkspaceId to null when the user has no workspaces', async () => {
    mockList.mockResolvedValue([]);

    const { result } = renderHook(() => useWorkspace(), { wrapper: WorkspaceProvider });
    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.currentWorkspaceId).toBeNull();
    expect(result.current.workspaces).toEqual([]);
  });

  it('stops loading and logs when the API call fails', async () => {
    const consoleSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
    mockList.mockRejectedValue(new Error('network down'));

    const { result } = renderHook(() => useWorkspace(), { wrapper: WorkspaceProvider });
    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.workspaces).toEqual([]);
    expect(consoleSpy).toHaveBeenCalledWith('Failed to load workspaces:', expect.any(Error));
    consoleSpy.mockRestore();
  });

  it('setCurrentWorkspaceId updates state and persists to localStorage', async () => {
    mockList.mockResolvedValue([workspace('ws-1'), workspace('ws-2')]);

    const { result } = renderHook(() => useWorkspace(), { wrapper: WorkspaceProvider });
    await waitFor(() => expect(result.current.loading).toBe(false));

    act(() => result.current.setCurrentWorkspaceId('ws-2'));

    expect(result.current.currentWorkspaceId).toBe('ws-2');
    expect(localStorage.getItem(STORAGE_KEY)).toBe('ws-2');
  });

  it('loads the current workspace Owner\'s entitlements and the user\'s plan', async () => {
    mockList.mockResolvedValue([workspace('ws-1'), workspace('ws-2')]);
    mockMine.mockResolvedValue({ plan: { key: 'free' }, entitlements: values(false), usage: {} });
    mockForWorkspace.mockImplementation(async (id: string) => ({
      workspace_id: id, entitlements: values(id === 'ws-2'), suspended: false, member_usage: { used: 0, suspended: 0 },
    }));

    const { result } = renderHook(() => useWorkspace(), { wrapper: WorkspaceProvider });
    await waitFor(() => expect(result.current.entitlements?.workspace_id).toBe('ws-1'));
    expect(result.current.entitlements?.entitlements.values.conversions).toBe(false);
    expect(result.current.plan?.plan.key).toBe('free');

    act(() => result.current.setCurrentWorkspaceId('ws-2'));
    await waitFor(() => expect(result.current.entitlements?.workspace_id).toBe('ws-2'));
    expect(result.current.entitlements?.entitlements.values.conversions).toBe(true);
  });

  it('reloads entitlements when the API refuses something for the plan', async () => {
    mockList.mockResolvedValue([workspace('ws-1')]);
    mockForWorkspace.mockResolvedValue({
      workspace_id: 'ws-1', entitlements: values(true), suspended: false, member_usage: { used: 0, suspended: 0 },
    });
    const { result } = renderHook(() => useWorkspace(), { wrapper: WorkspaceProvider });
    await waitFor(() => expect(result.current.entitlements?.entitlements.values.conversions).toBe(true));

    mockForWorkspace.mockResolvedValue({
      workspace_id: 'ws-1', entitlements: values(false), suspended: false, member_usage: { used: 0, suspended: 0 },
    });
    act(() => {
      window.dispatchEvent(new CustomEvent('shortas:upgrade-required', { detail: { key: 'conversions', value: false } }));
    });
    await waitFor(() => expect(result.current.entitlements?.entitlements.values.conversions).toBe(false));
  });
});
