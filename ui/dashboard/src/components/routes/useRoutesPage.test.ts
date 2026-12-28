import type { Mock } from 'vitest';
import { act, renderHook, waitFor } from '@testing-library/react';
import { apiService } from '../../services/api';
import { periodRange, SEARCH_DEBOUNCE_MS, useRoutesPage } from './useRoutesPage';
import { DEFAULT_ROUTES_QUERY, RoutesQuery } from './routeHelpers';

vi.mock('../../services/api', () => ({
  apiService: {
    routes: { list: vi.fn() },
    clickstream: { getRouteClicks: vi.fn() },
  },
}));

const mockedApi = apiService as unknown as {
  routes: { list: Mock };
  clickstream: { getRouteClicks: Mock };
};

const page = (ids: string[], totalCount = ids.length) => ({
  data: ids.map((id) => ({ id, link: id, dest: '', status: 'Active' })),
  pagination: { page: 1, page_size: 50, total_count: totalCount, total_pages: 1 },
});

const render = (query: Partial<RoutesQuery> = {}, clicksShown = true, workspaceId: string | null = 'ws1') =>
  renderHook(
    ({ q, shown }) => useRoutesPage(q, workspaceId, '7d', shown),
    { initialProps: { q: { ...DEFAULT_ROUTES_QUERY, ...query }, shown: clicksShown } }
  );

beforeEach(() => {
  vi.clearAllMocks();
  mockedApi.routes.list.mockResolvedValue(page(['r1', 'r2'], 142));
  mockedApi.clickstream.getRouteClicks.mockResolvedValue({ r1: 42 });
});

afterEach(() => {
  vi.useRealTimers();
});

describe('useRoutesPage', () => {
  it('loads one page of 50 with the query as server parameters', async () => {
    const { result } = render({ status: 'blocked', sort: 'link_asc', page: 3 });
    await waitFor(() => expect(result.current.loading).toBe(false));
    expect(mockedApi.routes.list).toHaveBeenCalledWith('ws1', {
      page: 3,
      page_size: 50,
      sort: 'link_asc',
      status: 'Blocked',
    });
    expect(result.current.routes.map((r) => r.id)).toEqual(['r1', 'r2']);
    expect(result.current.totalCount).toBe(142);
  });

  it('then loads click counts for that page\'s routes over the period', async () => {
    const { result } = render();
    await waitFor(() => expect(result.current.clicks).toEqual({ r1: 42 }));
    const [workspaceId, ids, from, to] = mockedApi.clickstream.getRouteClicks.mock.calls[0];
    expect(workspaceId).toBe('ws1');
    expect(ids).toEqual(['r1', 'r2']);
    expect(Math.round((to.getTime() - from.getTime()) / 86_400_000)).toBe(7);
  });

  it('asks for nothing until the workspace is known', async () => {
    const { result } = render({}, true, null);
    await act(async () => {});
    expect(result.current.loading).toBe(true);
    expect(mockedApi.routes.list).not.toHaveBeenCalled();
    expect(mockedApi.clickstream.getRouteClicks).not.toHaveBeenCalled();
  });

  it('does not ask for clicks while they are not shown', async () => {
    const { result } = render({}, false);
    await waitFor(() => expect(result.current.loading).toBe(false));
    expect(result.current.clicks).toBeNull();
    expect(mockedApi.clickstream.getRouteClicks).not.toHaveBeenCalled();
  });

  it('reports failed clicks without failing the table', async () => {
    mockedApi.clickstream.getRouteClicks.mockRejectedValue(new Error('down'));
    const { result } = render();
    await waitFor(() => expect(result.current.clicks).toBe('failed'));
    expect(result.current.error).toBeNull();
    expect(result.current.routes).toHaveLength(2);
  });

  it('reports a failed page load', async () => {
    mockedApi.routes.list.mockRejectedValue(new Error('down'));
    const { result } = render();
    await waitFor(() => expect(result.current.error).toMatch(/Failed to load routes/));
  });

  it('waits for typing to stop before searching', async () => {
    vi.useFakeTimers();
    const { rerender } = render();
    await act(async () => {
      vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS);
    });
    mockedApi.routes.list.mockClear();

    for (const search of ['p', 'pr', 'promo']) {
      rerender({ q: { ...DEFAULT_ROUTES_QUERY, search }, shown: true });
      await act(async () => {
        vi.advanceTimersByTime(100);
      });
    }
    expect(mockedApi.routes.list).not.toHaveBeenCalled();

    await act(async () => {
      vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS);
    });
    expect(mockedApi.routes.list).toHaveBeenCalledTimes(1);
    expect(mockedApi.routes.list).toHaveBeenCalledWith('ws1', expect.objectContaining({ search: 'promo', page: 1 }));
  });

  it('loads further pages of the same results for the rail', async () => {
    const { result } = render({ status: 'active' });
    await waitFor(() => expect(result.current.loading).toBe(false));
    mockedApi.routes.list.mockResolvedValue(page(['r3']));
    let more: any[] = [];
    await act(async () => {
      more = await result.current.loadPage(2);
    });
    expect(more.map((r) => r.id)).toEqual(['r3']);
    expect(mockedApi.routes.list).toHaveBeenLastCalledWith('ws1', expect.objectContaining({ page: 2, status: 'Active' }));
  });
});

describe('periodRange', () => {
  it('ends now and starts the period\'s days before', () => {
    const now = new Date('2026-12-08T12:00:00Z');
    const { from, to } = periodRange('30d', now);
    expect(to).toEqual(now);
    expect(from.toISOString()).toBe('2026-11-08T12:00:00.000Z');
  });
});
