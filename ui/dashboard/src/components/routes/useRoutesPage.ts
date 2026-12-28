import { useCallback, useEffect, useRef, useState } from 'react';
import { apiService, RouteDto } from '../../services/api';
import {
  ClicksPeriod,
  PERIOD_DAYS,
  ROUTES_PAGE_SIZE,
  RoutesQuery,
  statusParam,
} from './routeHelpers';

export const SEARCH_DEBOUNCE_MS = 300;

/**
 * Click counts for the listed routes: keyed by route id once loaded,
 * 'loading' while being fetched, 'failed' when the request failed, and
 * null when they are not shown (analytics paused, or no workspace).
 */
export type RouteClicks = Record<string, number> | 'loading' | 'failed' | null;

export interface RoutesPageData {
  routes: RouteDto[];
  totalCount: number;
  loading: boolean;
  error: string | null;
  clicks: RouteClicks;
  /** Loads the current page again, e.g. after a route was changed. */
  reload: () => Promise<void>;
  /** Loads another page of the same results, for the rail. */
  loadPage: (page: number) => Promise<RouteDto[]>;
}

/** Returns `value` once it has stopped changing for `delay` ms. */
export function useDebounced<T>(value: T, delay: number): T {
  const [debounced, setDebounced] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setDebounced(value), delay);
    return () => clearTimeout(t);
  }, [value, delay]);
  return debounced;
}

/** Period [from, to] ending now. */
export const periodRange = (period: ClicksPeriod, now = new Date()): { from: Date; to: Date } => {
  const from = new Date(now);
  from.setDate(from.getDate() - PERIOD_DAYS[period]);
  return { from, to: now };
};

/**
 * One server page of routes for the current query, plus click counts for
 * that page's routes over the chosen period.
 */
export function useRoutesPage(
  query: RoutesQuery,
  workspaceId: string | null,
  period: ClicksPeriod,
  clicksShown: boolean
): RoutesPageData {
  const search = useDebounced(query.search.trim(), SEARCH_DEBOUNCE_MS);
  const [routes, setRoutes] = useState<RouteDto[]>([]);
  const [totalCount, setTotalCount] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [clicks, setClicks] = useState<RouteClicks>(null);
  // Only the latest request may update state.
  const requestRef = useRef(0);

  const listParams = useCallback(
    (page: number) => ({
      page,
      page_size: ROUTES_PAGE_SIZE,
      sort: query.sort,
      ...(search ? { search } : {}),
      ...(statusParam(query.status) ? { status: statusParam(query.status) } : {}),
    }),
    [query.sort, query.status, search]
  );

  const loadClicks = useCallback(
    async (ids: string[], request: number) => {
      if (!clicksShown || !workspaceId) {
        setClicks(null);
        return;
      }
      setClicks('loading');
      try {
        const { from, to } = periodRange(period);
        const counts = await apiService.clickstream.getRouteClicks(workspaceId, ids, from, to);
        if (requestRef.current === request) setClicks(counts);
      } catch {
        if (requestRef.current === request) setClicks('failed');
      }
    },
    [clicksShown, workspaceId, period]
  );

  // Routes are always listed for one workspace: loading until it is known.
  const load = useCallback(async () => {
    if (!workspaceId) return;
    const request = ++requestRef.current;
    setLoading(true);
    setError(null);
    try {
      const response = await apiService.routes.list(workspaceId, listParams(query.page));
      if (requestRef.current !== request) return;
      const data = response.data ?? [];
      setRoutes(data);
      setTotalCount(response.pagination?.total_count ?? data.length);
      setLoading(false);
      await loadClicks(data.map((r) => r.id).filter((id): id is string => !!id), request);
    } catch (err) {
      if (requestRef.current !== request) return;
      console.error('Failed to fetch routes:', err);
      setError('Failed to load routes. Please try again.');
      setLoading(false);
    }
  }, [workspaceId, listParams, query.page, loadClicks]);

  useEffect(() => {
    load();
  }, [load]);

  const loadPage = useCallback(
    async (page: number) => {
      if (!workspaceId) return [];
      const response = await apiService.routes.list(workspaceId, listParams(page));
      return response.data ?? [];
    },
    [workspaceId, listParams]
  );

  return { routes, totalCount, loading, error, clicks, reload: load, loadPage };
}
