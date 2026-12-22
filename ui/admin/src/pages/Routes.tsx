import React, { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { AlertCircle, Link2, Search, X } from 'lucide-react';
import { AdminRoute, api, RouteStatus, shortUrl, STATUS_LABELS } from '../api';
import Pager from '../components/Pager';
import { useLoad } from '../components/useLoad';
import { useFilters, useUrlPages } from '../components/usePages';

const STATUSES = Object.keys(STATUS_LABELS) as RouteStatus[];

const STATUS_BADGE_CLASS: Record<RouteStatus, string> = {
  active: 'badge badge-ok',
  safety: 'badge badge-danger',
  admin: 'badge badge-danger',
  plan: 'badge badge-warn',
};

/**
 * A blocked Owner stops their routes with the same status as an
 * administrator's block of the route, but lifting it is a different action.
 */
export const StatusBadge: React.FC<{ route: Pick<AdminRoute, 'status' | 'threat' | 'adminBlockedAt'> }> = ({
  route,
}) => (
  <span className={STATUS_BADGE_CLASS[route.status]}>
    <span className="badge-dot" aria-hidden="true" />
    {route.status === 'admin' && !route.adminBlockedAt ? 'Owner blocked' : STATUS_LABELS[route.status]}
    {route.status === 'safety' && route.threat ? `: ${route.threat}` : ''}
  </span>
);

/** Main routes of every workspace, filtered by how they are served. */
const Routes: React.FC = () => {
  const [filter, setFilters] = useFilters();
  const status = filter('status') as RouteStatus | '';
  const [owner, threat, domain, q] = [filter('owner'), filter('threat'), filter('domain'), filter('q')];
  const workspace = filter('workspace');
  const inWorkspace = useLoad(async () => (workspace ? api.workspace(workspace) : null), [workspace]);
  const allowed = filter('allowed') === 'true';
  const [draft, setDraft] = useState(q);
  const [domainDraft, setDomainDraft] = useState(domain);
  useEffect(() => setDraft(q), [q]);
  useEffect(() => setDomainDraft(domain), [domain]);

  const {
    items: routes,
    error,
    loading,
    pager,
  } = useUrlPages(
    (cursor) => api.routes({ status, owner, threat, domain, workspace, allowed: allowed || undefined, q, cursor }),
    [status, owner, threat, domain, workspace, allowed, q]
  );

  const hasFilters = Boolean(q || status || threat || domain || allowed);
  const clearFilters = () => {
    setDraft('');
    setDomainDraft('');
    setFilters({ q: '', status: '', threat: '', domain: '', allowed: '' });
  };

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
            setFilters({ q: draft.trim(), domain: domainDraft.trim() });
          }}
        >
          <div className="search-field">
            <Search size={15} className="search-field-icon" aria-hidden="true" />
            <input
              type="search"
              aria-label="Search short URL or destination"
              placeholder="Short URL or destination"
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
            />
          </div>
          <input
            className="domain-field"
            aria-label="Domain"
            placeholder="Domain, e.g. go.acme.com"
            value={domainDraft}
            onChange={(e) => setDomainDraft(e.target.value)}
          />
          <select
            aria-label="Status"
            value={allowed ? 'allowed' : status}
            onChange={({ target: { value } }) =>
              setFilters(value === 'allowed' ? { status: '', allowed: 'true' } : { status: value, allowed: '' })
            }
          >
            <option value="">Any status</option>
            {STATUSES.map((s) => (
              <option key={s} value={s}>
                {STATUS_LABELS[s]}
              </option>
            ))}
            <option value="allowed">Allowed although flagged</option>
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
            Owned by <Link to={`/users/${encodeURIComponent(owner)}`}>{routes?.[0]?.ownerEmail ?? owner}</Link>
          </span>
          <span className="meta-dot">·</span>
          <button type="button" className="btn btn-link" onClick={() => setFilters({ owner: '' })}>
            Show every owner
          </button>
        </div>
      )}

      {workspace && (
        <div className="filter-banner">
          <span>
            In workspace <Link to={`/workspaces/${workspace}`}>{inWorkspace.data?.name ?? workspace}</Link>
          </span>
          <span className="meta-dot">·</span>
          <button type="button" className="btn btn-link" onClick={() => setFilters({ workspace: '' })}>
            Show every workspace
          </button>
        </div>
      )}

      {error && (
        <div className="alert alert-error" role="alert">
          <AlertCircle size={16} aria-hidden="true" />
          <span>{error}</span>
        </div>
      )}
      {loading && !routes && (
        <div className="loading-state">
          <span className="spinner" aria-hidden="true" />
          <span>Loading…</span>
        </div>
      )}
      {routes && routes.length === 0 && (
        <div className="table-card">
          <div className="empty-state">
            <div className="empty-state-icon" aria-hidden="true">
              <Link2 size={18} />
            </div>
            <p>No routes match.</p>
          </div>
        </div>
      )}
      {routes && routes.length > 0 && (
        <div className="table-card">
          <div className="table-scroll">
            <table className="table-cards">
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
                    <td className="cell-break cell-url">
                      <Link className="cell-primary" to={`/routes/${r.id}`}>
                        {shortUrl(r)}
                      </Link>
                    </td>
                    <td data-label="Destination" className="truncate muted" title={r.dest ?? undefined}>
                      {r.dest ?? '—'}
                    </td>
                    <td data-label="Status">
                      <StatusBadge route={r} />
                    </td>
                    <td data-label="Workspace">
                      {r.workspaceId ? (
                        <Link to={`/workspaces/${r.workspaceId}`}>{r.workspace ?? r.workspaceId}</Link>
                      ) : (
                        <span className="muted">—</span>
                      )}
                    </td>
                    <td data-label="Owner" className="cell-break">
                      {r.ownerId ? (
                        <Link to={`/users/${encodeURIComponent(r.ownerId)}`}>{r.ownerEmail ?? r.ownerId}</Link>
                      ) : (
                        <span className="muted">—</span>
                      )}
                    </td>
                    <td data-label="Created" className="nowrap muted small">{new Date(r.createdAt).toLocaleDateString()}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
      <Pager label="Routes" {...pager} />
    </>
  );
};

export default Routes;
