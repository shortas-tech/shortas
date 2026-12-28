import React, { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { api, formatValue } from '../api';
import LedgerTable, { Cell, Column, None, Row } from '../components/LedgerTable';
import { Toolbar } from '../components/ListParts';
import PageHeader from '../components/PageHeader';
import Pager from '../components/Pager';
import { LoadState, NoMatch } from '../components/States';
import StatusLabel from '../components/StatusLabel';
import { useLoad } from '../components/useLoad';
import { useFilters, useUrlPages } from '../components/usePages';

const COLUMNS: Column[] = [
  { name: 'User', area: 'user', width: '25%' },
  { name: 'Plan', area: 'plan', width: '9%' },
  { name: 'Grants', area: 'grants', width: '18%' },
  { name: 'Workspaces', area: 'workspaces', width: '10%', num: true },
  { name: 'Routes', area: 'routes', width: '8%', num: true },
  { name: 'Signed up', area: 'created', width: '11%' },
  { name: 'Blocked', area: 'blocked', width: '19%' },
];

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
    (cursor) => api.users({ q, plan_id: plan, blocked: blocked === '' ? undefined : blocked === 'true', cursor }),
    [q, plan, blocked]
  );

  const hasFilters = Boolean(q || plan || blocked);
  const clearFilters = () => {
    setDraft('');
    setFilters({ q: '', plan: '', blocked: '' });
  };

  return (
    <>
      <PageHeader title="Users" subtitle="Search accounts, inspect plan assignments, and manage access status." />

      <Toolbar
        onSearch={() => setFilters({ q: draft.trim() })}
        onClear={hasFilters ? clearFilters : undefined}
      >
        <input
          className="list-search"
          type="search"
          aria-label="Search by email or name"
          placeholder="Email or name"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
        />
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
      </Toolbar>

      <LoadState error={error} loading={loading && !users} />
      {users && users.length === 0 && <NoMatch text="No users match." />}
      {users && users.length > 0 && (
        <LedgerTable
          opens
          columns={COLUMNS}
          pairs={['minmax(0, 1.7fr) minmax(0, 1fr) minmax(0, 0.8fr) minmax(0, 1.2fr)', 'user plan workspaces created', 'user grants routes blocked']}
        >
          {users.map((u) => (
            <Row key={u.id}>
              <Cell area="user">
                <div className="stack">
                  <span className="row">
                    <Link className="ledger-name" to={`/users/${encodeURIComponent(u.id)}`}>
                      {u.email}
                    </Link>
                    {u.is_admin && <StatusLabel tone="info">admin</StatusLabel>}
                  </span>
                  {u.name && <span className="ledger-detail">{u.name}</span>}
                </div>
              </Cell>
              <Cell area="plan" label="Plan">{u.plan_name}</Cell>
              <Cell area="grants" label="Grants">
                {u.grants && u.grants.length > 0 ? (
                  <span className="row">
                    {u.grants.map((g) => (
                      <span key={g.key} className="tag">
                        {g.key}: {formatValue(g.value)}
                      </span>
                    ))}
                  </span>
                ) : (
                  <None />
                )}
              </Cell>
              <Cell area="workspaces" label="Workspaces" num>{u.owned_workspaces.toLocaleString()}</Cell>
              <Cell area="routes" label="Routes" num>{u.routes.toLocaleString()}</Cell>
              <Cell area="created" label="Signed up" className="muted">{new Date(u.created_at).toLocaleDateString()}</Cell>
              <Cell area="blocked" label="Blocked" wide={!!u.blocked_at}>
                {u.blocked_at ? (
                  <span className="stack">
                    <StatusLabel tone="bad">Blocked {new Date(u.blocked_at).toLocaleDateString()}</StatusLabel>
                    <span className="clamp" title={u.blocked_reason ?? undefined}>
                      {u.blocked_reason}
                    </span>
                  </span>
                ) : (
                  <None />
                )}
              </Cell>
            </Row>
          ))}
        </LedgerTable>
      )}
      <Pager label="Users" {...pager} />
    </>
  );
};

export default Users;
