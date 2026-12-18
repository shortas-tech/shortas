import React, { useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import { AdminRoute, api, errorMessage, RouteStatus, shortUrl, STATUS_LABELS } from '../api';
import { useLoad } from '../components/useLoad';

const STATUSES = Object.keys(STATUS_LABELS) as RouteStatus[];

export const StatusBadge: React.FC<{ route: Pick<AdminRoute, 'status' | 'threat'> }> = ({ route }) => (
  <span className={route.status === 'active' ? 'badge badge-ok' : 'badge badge-danger'}>
    {STATUS_LABELS[route.status]}
    {route.status === 'safety' && route.threat ? `: ${route.threat}` : ''}
  </span>
);

/** Main routes of every workspace, filtered by how they are served. */
const Routes: React.FC = () => {
  const [search, setSearch] = useSearchParams();
  const status = (search.get('status') ?? '') as RouteStatus | '';
  const owner = search.get('owner') ?? '';
  const threat = search.get('threat') ?? '';
  const q = search.get('q') ?? '';
  const [draft, setDraft] = useState(q);
  const [more, setMore] = useState<{ items: AdminRoute[]; next?: string | null; error?: string }>({ items: [] });

  const query = { status, owner, threat, q };
  const page = useLoad(async () => {
    setMore({ items: [] });
    return api.routes(query);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [status, owner, threat, q]);

  const set = (key: string, value: string) => {
    const next = new URLSearchParams(search);
    if (value) next.set(key, value);
    else next.delete(key);
    setSearch(next);
  };

  const next = more.next !== undefined ? more.next : page.data?.nextCursor;
  const loadMore = async () => {
    if (!next) return;
    try {
      const p = await api.routes({ ...query, cursor: next });
      setMore((m) => ({ items: [...m.items, ...p.items], next: p.nextCursor ?? null }));
    } catch (e) {
      setMore((m) => ({ ...m, error: errorMessage(e) }));
    }
  };
  const routes = [...(page.data?.items ?? []), ...more.items];

  return (
    <>
      <h1>Routes</h1>
      <form
        className="filters"
        role="search"
        onSubmit={(e) => {
          e.preventDefault();
          set('q', draft.trim());
        }}
      >
        <input
          type="search"
          aria-label="Search short link or destination"
          placeholder="Short link or destination"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
        />
        <select aria-label="Status" value={status} onChange={(e) => set('status', e.target.value)}>
          <option value="">Any status</option>
          {STATUSES.map((s) => (
            <option key={s} value={s}>
              {STATUS_LABELS[s]}
            </option>
          ))}
        </select>
        <button type="submit" className="btn">
          Search
        </button>
      </form>
      {owner && (
        <p className="muted small">
          Owned by <Link to={`/users/${encodeURIComponent(owner)}`}>{routes[0]?.ownerEmail ?? owner}</Link> ·{' '}
          <button type="button" className="btn btn-link" onClick={() => set('owner', '')}>
            Show every owner
          </button>
        </p>
      )}

      {page.error && <p className="form-error">{page.error}</p>}
      {page.loading && !page.data && <p className="muted">Loading…</p>}
      {page.data && routes.length === 0 && <p className="muted">No routes match.</p>}
      {routes.length > 0 && (
        <table>
          <thead>
            <tr>
              <th>Short link</th>
              <th>Destination</th>
              <th>Status</th>
              <th>Workspace</th>
              <th>Owner</th>
              <th>Created</th>
            </tr>
          </thead>
          <tbody>
            {routes.map((r) => (
              <tr key={r.id}>
                <td>
                  <Link to={`/routes/${r.id}`}>{shortUrl(r)}</Link>
                </td>
                <td className="truncate" title={r.dest ?? undefined}>
                  {r.dest}
                </td>
                <td>
                  <StatusBadge route={r} />
                </td>
                <td>{r.workspace}</td>
                <td>
                  {r.ownerId ? <Link to={`/users/${encodeURIComponent(r.ownerId)}`}>{r.ownerEmail ?? r.ownerId}</Link> : '—'}
                </td>
                <td>{new Date(r.createdAt).toLocaleDateString()}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {more.error && <p className="form-error">{more.error}</p>}
      {next && (
        <button type="button" className="btn" onClick={loadMore}>
          Load more
        </button>
      )}
    </>
  );
};

export default Routes;
