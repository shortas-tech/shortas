import React, { useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import { AlertCircle, Search, Users as UsersIcon, X } from 'lucide-react';
import { api, AdminUser, errorMessage } from '../api';
import { useLoad } from '../components/useLoad';

/** Every user, searchable by email or name, filterable by plan and block. */
const Users: React.FC = () => {
  const [search, setSearch] = useSearchParams();
  const q = search.get('q') ?? '';
  const plan = search.get('plan') ?? '';
  const blocked = search.get('blocked') ?? '';
  const [draft, setDraft] = useState(q);
  const [more, setMore] = useState<{ items: AdminUser[]; next?: string | null; error?: string }>({ items: [] });

  const plans = useLoad(api.plans, []);
  const page = useLoad(async () => {
    setMore({ items: [] });
    return api.users({ q, plan, blocked: blocked === '' ? undefined : blocked === 'true' });
  }, [q, plan, blocked]);

  const set = (key: string, value: string) => {
    const next = new URLSearchParams(search);
    if (value) next.set(key, value);
    else next.delete(key);
    setSearch(next);
  };

  const hasFilters = Boolean(q || plan || blocked);
  const clearFilters = () => {
    setDraft('');
    setSearch({});
  };

  const next = more.next !== undefined ? more.next : page.data?.nextCursor;
  const loadMore = async () => {
    if (!next) return;
    try {
      const p = await api.users({ q, plan, blocked: blocked === '' ? undefined : blocked === 'true', cursor: next });
      setMore((m) => ({ items: [...m.items, ...p.items], next: p.nextCursor ?? null }));
    } catch (e) {
      setMore((m) => ({ ...m, error: errorMessage(e) }));
    }
  };
  const users = [...(page.data?.items ?? []), ...more.items];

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
            set('q', draft.trim());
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
          <select aria-label="Plan" value={plan} onChange={(e) => set('plan', e.target.value)}>
            <option value="">All plans</option>
            {plans.data?.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
          <select aria-label="Blocked" value={blocked} onChange={(e) => set('blocked', e.target.value)}>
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
      {page.data && users.length === 0 && (
        <div className="table-card">
          <div className="empty-state">
            <div className="empty-state-icon" aria-hidden="true">
              <UsersIcon size={18} />
            </div>
            <p>No users match.</p>
          </div>
        </div>
      )}
      {users.length > 0 && (
        <div className="table-card">
          <div className="table-scroll">
            <table>
              <thead>
                <tr>
                  <th>User</th>
                  <th>Plan</th>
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
                    <td>
                      <span className="badge badge-neutral">{u.planName}</span>
                    </td>
                    <td className="num">{u.ownedWorkspaces.toLocaleString()}</td>
                    <td className="num">{u.routes.toLocaleString()}</td>
                    <td className="nowrap muted small">{new Date(u.createdAt).toLocaleDateString()}</td>
                    <td>
                      {u.blockedAt ? (
                        <span className="badge badge-danger badge-wrap" title={u.blockedReason ?? undefined}>
                          <span className="badge-dot" aria-hidden="true" />
                          Blocked {new Date(u.blockedAt).toLocaleDateString()}: {u.blockedReason}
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

export default Users;
