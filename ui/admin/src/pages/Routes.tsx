import React, { useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import { AlertCircle, Link2, Search, X } from 'lucide-react';
import { AdminRoute, api, errorMessage, RouteStatus, shortUrl, STATUS_LABELS } from '../api';
import { useLoad } from '../components/useLoad';

const STATUSES = Object.keys(STATUS_LABELS) as RouteStatus[];

const STATUS_BADGE_CLASS: Record<RouteStatus, string> = {
  active: 'badge badge-ok',
  safety: 'badge badge-danger',
  admin: 'badge badge-danger',
  plan: 'badge badge-warn',
};

export const StatusBadge: React.FC<{ route: Pick<AdminRoute, 'status' | 'threat'> }> = ({ route }) => (
  <span className={STATUS_BADGE_CLASS[route.status]}>
    <span className="badge-dot" aria-hidden="true" />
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

  const hasFilters = Boolean(q || status || threat);
  const clearFilters = () => {
    setDraft('');
    const next = new URLSearchParams();
    if (owner) next.set('owner', owner);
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
      <div className="page-header">
        <div className="page-header-main">
          <h1>Routes</h1>
          <p className="page-subtitle">Inspect short links, destination targets, and active moderation blocks.</p>
        </div>
      </div>

      <div className="filters-card">
        <form
          className="filters"
          role="search"
          onSubmit={(e) => {
            e.preventDefault();
            set('q', draft.trim());
          }}
        >
          <div className="search-field">
            <Search size={15} className="search-field-icon" aria-hidden="true" />
            <input
              type="search"
              aria-label="Search short link or destination"
              placeholder="Short link or destination"
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
            />
          </div>
          <select aria-label="Status" value={status} onChange={(e) => set('status', e.target.value)}>
            <option value="">Any status</option>
            {STATUSES.map((s) => (
              <option key={s} value={s}>
                {STATUS_LABELS[s]}
              </option>
            ))}
          </select>
          <button type="submit" className="btn btn-primary">
            Search
          </button>
          {hasFilters && (
            <button type="button" className="btn btn-sm" onClick={clearFilters}>
              <X size={14} aria-hidden="true" /> Clear
            </button>
          )}
        </form>
      </div>

      {owner && (
        <div className="filter-banner">
          <span>
            Owned by <Link to={`/users/${encodeURIComponent(owner)}`}>{routes[0]?.ownerEmail ?? owner}</Link>
          </span>
          <span className="meta-dot">·</span>
          <button type="button" className="btn btn-link" onClick={() => set('owner', '')}>
            Show every owner
          </button>
        </div>
      )}

      {page.error && (
        <div className="alert alert-error" role="alert">
          <AlertCircle size={16} aria-hidden="true" />
          <span>{page.error}</span>
        </div>
      )}
      {page.loading && !page.data && (
        <div className="loading-state">
          <span className="spinner" aria-hidden="true" />
          <span>Loading…</span>
        </div>
      )}
      {page.data && routes.length === 0 && (
        <div className="table-card">
          <div className="empty-state">
            <div className="empty-state-icon" aria-hidden="true">
              <Link2 size={18} />
            </div>
            <p>No routes match.</p>
          </div>
        </div>
      )}
      {routes.length > 0 && (
        <div className="table-card">
          <div className="table-scroll">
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
                    <td className="nowrap">
                      <Link className="cell-primary" to={`/routes/${r.id}`}>
                        {shortUrl(r)}
                      </Link>
                    </td>
                    <td className="truncate muted" title={r.dest ?? undefined}>
                      {r.dest ?? '—'}
                    </td>
                    <td>
                      <StatusBadge route={r} />
                    </td>
                    <td>{r.workspace ?? <span className="muted">—</span>}</td>
                    <td className="nowrap">
                      {r.ownerId ? (
                        <Link to={`/users/${encodeURIComponent(r.ownerId)}`}>{r.ownerEmail ?? r.ownerId}</Link>
                      ) : (
                        <span className="muted">—</span>
                      )}
                    </td>
                    <td className="nowrap muted small">{new Date(r.createdAt).toLocaleDateString()}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
      {more.error && (
        <div className="alert alert-error" role="alert">
          <AlertCircle size={16} aria-hidden="true" />
          <span>{more.error}</span>
        </div>
      )}
      {next && (
        <div className="load-more-row">
          <button type="button" className="btn" onClick={loadMore}>
            Load more
          </button>
        </div>
      )}
    </>
  );
};

export default Routes;
