import { useState } from 'react';
import { useLocation, useSearchParams } from 'react-router-dom';
import { Page } from '../api';
import { PagerProps } from './Pager';
import { useLoad } from './useLoad';

/** A page's cursor (empty for the first) and how many rows come before it, if known. */
interface Start {
  cursor: string;
  offset?: number;
}

/** The page shown, and the pages passed on the way to it. */
interface Position extends Start {
  earlier: Start[];
}

const FIRST: Position = { cursor: '', offset: 0, earlier: [] };

const range = (offset: number | undefined, count: number) =>
  offset === undefined || count === 0 ? undefined : `${(offset + 1).toLocaleString()}–${(offset + count).toLocaleString()}`;

export interface Pages<T> {
  /** Null until the first page has loaded, and after an error. */
  items: T[] | null;
  error: string | null;
  loading: boolean;
  pager: PagerProps;
}

/** The API's cursors only go forward, so going back uses the cursors passed. */
function useCursor<T>(
  load: (cursor: string) => Promise<Page<T>>,
  deps: unknown[],
  position: Position,
  go: (to: Position) => void
): Pages<T> {
  // The position is kept with its rows: the old page stays up while the next loads.
  const { data, error, loading } = useLoad(
    async () => ({ ...(await load(position.cursor)), at: position }),
    [...deps, position.cursor]
  );
  const { earlier } = position;
  const pager: PagerProps = { loading };
  if (earlier.length > 0) {
    pager.previous = () => go({ ...earlier[earlier.length - 1], earlier: earlier.slice(0, -1) });
  } else if (position.cursor) {
    pager.first = () => go(FIRST);
  }
  if (data) {
    const { at, items, next_cursor: nextCursor } = data;
    pager.range = range(at.offset, items.length);
    if (nextCursor) {
      pager.next = () =>
        go({
          cursor: nextCursor,
          offset: at.offset === undefined ? undefined : at.offset + items.length,
          earlier: [...at.earlier, { cursor: at.cursor, offset: at.offset }],
        });
    }
  }
  return { items: data?.items ?? null, error, loading, pager };
}

/** Pages kept by the component; back to the first whenever `key` changes. */
export function usePages<T>(load: (cursor: string) => Promise<Page<T>>, key: string): Pages<T> {
  const [state, setState] = useState({ key, position: FIRST });
  const position = state.key === key ? state.position : FIRST;
  return useCursor(load, [key], position, (to) => setState({ key, position: to }));
}

/**
 * Pages kept in the page's URL (`cursor`), so that going back from a detail
 * page returns to them. The pages before are kept in the history entry: a
 * copied link does not have them and offers the first page instead.
 */
export function useUrlPages<T>(load: (cursor: string) => Promise<Page<T>>, deps: unknown[]): Pages<T> {
  const [search, setSearch] = useSearchParams();
  const { state } = useLocation();
  const cursor = search.get('cursor') ?? '';
  const known = (state as { page?: Omit<Position, 'cursor'> } | null)?.page;
  const position: Position = cursor ? { cursor, offset: known?.offset, earlier: known?.earlier ?? [] } : FIRST;

  return useCursor(load, deps, position, ({ cursor: to, ...page }) => {
    const next = new URLSearchParams(search);
    if (to) next.set('cursor', to);
    else next.delete('cursor');
    setSearch(next, { state: { page } });
    document.querySelector('main')?.scrollIntoView?.();
  });
}

/** The filters in the page's URL. Changing any returns to the first page. */
export function useFilters(): [(key: string) => string, (values: Record<string, string>) => void] {
  const [search, setSearch] = useSearchParams();
  const set = (values: Record<string, string>) => {
    const next = new URLSearchParams(search);
    next.delete('cursor');
    for (const [key, value] of Object.entries(values)) {
      if (value) next.set(key, value);
      else next.delete(key);
    }
    setSearch(next);
  };
  return [(key) => search.get(key) ?? '', set];
}

/** Pages of rows already loaded. */
export function useRows<T>(rows: T[], size = 10): { rows: T[]; pager: PagerProps } {
  const [wanted, setPage] = useState(0);
  const page = Math.min(wanted, Math.max(0, Math.ceil(rows.length / size) - 1));
  const shown = rows.slice(page * size, (page + 1) * size);
  return {
    rows: shown,
    pager: {
      range: `${range(page * size, shown.length) ?? 0} of ${rows.length.toLocaleString()}`,
      previous: page > 0 ? () => setPage(page - 1) : undefined,
      next: (page + 1) * size < rows.length ? () => setPage(page + 1) : undefined,
    },
  };
}
