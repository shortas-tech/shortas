import React, { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { AlertCircle, Search, Users as UsersIcon, X } from 'lucide-react';
import { api, formatValue } from '../api';
import Pager from '../components/Pager';
import { useLoad } from '../components/useLoad';
import { useFilters, useUrlPages } from '../components/usePages';

/** Every user, searchable by email or name, filterable by plan and block. */
const Users: React.FC = () => {
  const [filter, setFilters] = useFilters();
  const [q, plan, blocked] = [filter('q'), filter('plan'), filter('blocked')];
  const [draft, setDraft] = useState(q);
  useEffect(() => setDraft(q), [q]);

  const plans = useLoad(api.plans, []);
  const {
    items: users,
    error,
    loading,
    pager,
  } = useUrlPages(
    (cursor) => api.users({ q, plan, blocked: blocked === '' ? undefined : blocked === 'true', cursor }),
    [q, plan, blocked]
  );

  const hasFilters = Boolean(q || plan || blocked);
  const clearFilters = () => {
    setDraft('');
    setFilters({ q: '', plan: '', blocked: '' });
  };

  return (
    <>
      <div className="page-header">
        <div className="page-header-main">
          <h1>Users</h1>
          <p className="page-subtitle">Search accounts, inspect plan assignments, and manage access status.</p>
        </div>
      </div>

      <div className="filters-card">
        <form
          className="filters"
          role="search"
          onSubmit={(e) => {
            e.preventDefault();
            setFilters({ q: draft.trim() });
          }}
        >
          <div className="search-field">
            <Search size={15} className="search-field-icon" aria-hidden="true" />
            <input
              type="search"
              aria-label="Search by email or name"
              placeholder="Email or name"
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
            />
          </div>
          <select aria-label="Plan" value={plan} onChange={(e) => setFilters({ plan: e.target.value })}>
            <option value="">All plans</option>
            {plans.data?.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
          <select aria-label="Blocked" value={blocked} onChange={(e) => setFilters({ blocked: e.target.value })}>
            <option value="">Blocked or not</option>
            <option value="true">Blocked</option>
            <option value="false">Not blocked</option>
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

      {error && (
        <div className="alert alert-error" role="alert">
          <AlertCircle size={16} aria-hidden="true" />
          <span>{error}</span>
        </div>
      )}
      {loading && !users && (
        <div className="loading-state">
          <span className="spinner" aria-hidden="true" />
          <span>Loading…</span>
        </div>
      )}
      {users && users.length === 0 && (
        <div className="table-card">
          <div className="empty-state">
            <div className="empty-state-icon" aria-hidden="true">
              <UsersIcon size={18} />
            </div>
            <p>No users match.</p>
          </div>
        </div>
      )}
      {users && users.length > 0 && (
        <div className="table-card">
          <div className="table-scroll">
            <table className="table-cards">
              <thead>
                <tr>
                  <th>User</th>
                  <th>Plan</th>
                  <th>Grants</th>
                  <th className="num">Workspaces</th>
                  <th className="num">Routes</th>
                  <th>Signed up</th>
                  <th>Blocked</th>
                </tr>
              </thead>
              <tbody>
                {users.map((u) => (
                  <tr key={u.id}>
                    <td>
                      <div className="cell-stack">
                        <div className="cell-row">
                          <Link className="cell-primary" to={`/users/${encodeURIComponent(u.id)}`}>
                            {u.email}
                          </Link>
                          {u.isAdmin && <span className="badge">admin</span>}
                        </div>
                        {u.name && <span className="muted small">{u.name}</span>}
                      </div>
                    </td>
                    <td data-label="Plan">
                      <span className="badge badge-neutral">{u.planName}</span>
                    </td>
                    <td data-label="Grants">
                      {u.grants && u.grants.length > 0 ? (
                        <div className="badge-list">
                          {u.grants.map((g) => (
                            <span key={g.key} className="badge">
                              {g.key}: {formatValue(g.value)}
                            </span>
                          ))}
                        </div>
                      ) : (
                        <span className="muted">—</span>
                      )}
                    </td>
                    <td data-label="Workspaces" className="num">{u.ownedWorkspaces.toLocaleString()}</td>
                    <td data-label="Routes" className="num">{u.routes.toLocaleString()}</td>
                    <td data-label="Signed up" className="nowrap muted small">{new Date(u.createdAt).toLocaleDateString()}</td>
                    <td data-label="Blocked">
                      {u.blockedAt ? (
                        <span className="badge badge-danger badge-wrap" title={u.blockedReason ?? undefined}>
                          <span className="badge-dot" aria-hidden="true" />
                          <span className="clamp">
                            Blocked {new Date(u.blockedAt).toLocaleDateString()}: {u.blockedReason}
                          </span>
                        </span>
                      ) : (
                        <span className="muted">—</span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
      <Pager label="Users" {...pager} />
    </>
  );
};

export default Users;
