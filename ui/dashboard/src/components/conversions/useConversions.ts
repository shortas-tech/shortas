import { useEffect, useState } from 'react';
import { apiService, ConversionSummaryItem, WorkspaceConversionSummary } from '../../services/api';
import { periodDates } from './analyticsFormat';

/** The route page's ranges, as whole UTC days like the statistics API counts them. */
export const RANGE_DAYS: Record<string, number> = { '24h': 1, '7d': 7, '30d': 30, '90d': 90 };

/** A request's latest result. While the next one loads, the previous result stays. */
export interface Loaded<T> {
  data: T | null;
  failed: boolean;
  refreshing: boolean;
}

function useLoaded<T>(load: (() => Promise<T>) | null, deps: unknown[]): Loaded<T> {
  const [state, setState] = useState<Loaded<T>>({ data: null, failed: false, refreshing: false });
  useEffect(() => {
    if (!load) {
      setState({ data: null, failed: false, refreshing: false });
      return;
    }
    let current = true;
    setState((s) => ({ ...s, refreshing: true }));
    // Through a promise, so a loader that throws counts as a failed request.
    Promise.resolve()
      .then(load)
      .then((data) => current && setState({ data: data ?? null, failed: false, refreshing: false }))
      .catch(() => current && setState({ data: null, failed: true, refreshing: false }));
    return () => {
      current = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
  return state;
}

/** A workspace's conversions in a period of UTC days, both included. */
export const useWorkspaceConversions = (
  workspaceId: string | null | undefined,
  from: string,
  to: string
): Loaded<WorkspaceConversionSummary> =>
  useLoaded(workspaceId ? () => apiService.conversions.workspaceSummary(workspaceId, { from, to }) : null, [
    workspaceId,
    from,
    to,
  ]);

/** The conversions covering one route, each with its figures for the route's range. */
export const useRouteConversions = (
  workspaceId: string | null | undefined,
  routeId: string | null | undefined,
  range: string
): Loaded<ConversionSummaryItem[]> =>
  useLoaded(
    workspaceId && routeId
      ? () => apiService.conversions.routeSummary(workspaceId, routeId, periodDates(RANGE_DAYS[range] ?? 7))
      : null,
    [workspaceId, routeId, range]
  );

/** The period's conversions over every conversion covering a route. */
export const routeConversionTotal = (items: ConversionSummaryItem[]): number =>
  items.reduce((sum, i) => sum + i.summary.current.conversions, 0);
