import React, { useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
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
      <h1>Users</h1>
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
          aria-label="Search by email or name"
          placeholder="Email or name"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
        />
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
        <button type="submit" className="btn">
          Search
        </button>
      </form>

      {page.error && <p className="form-error">{page.error}</p>}
      {page.loading && !page.data && <p className="muted">Loading…</p>}
      {page.data && users.length === 0 && <p className="muted">No users match.</p>}
      {users.length > 0 && (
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
                  <Link to={`/users/${encodeURIComponent(u.id)}`}>{u.email}</Link>
                  {u.name && <div className="muted small">{u.name}</div>}
                  {u.isAdmin && <span className="badge">admin</span>}
                </td>
                <td>{u.planName}</td>
                <td className="num">{u.ownedWorkspaces}</td>
                <td className="num">{u.routes}</td>
                <td>{new Date(u.createdAt).toLocaleDateString()}</td>
                <td>
                  {u.blockedAt ? (
                    <span className="badge badge-danger" title={u.blockedReason ?? undefined}>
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

export default Users;
