import React, { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { api } from '../api';
import LedgerTable, { Cell, Column, None, Row } from '../components/LedgerTable';
import { FilterNote, Toolbar } from '../components/ListParts';
import OwnerLink from '../components/OwnerLink';
import PageHeader from '../components/PageHeader';
import Pager from '../components/Pager';
import { LoadState, NoMatch, PlanSuspended } from '../components/States';
import { useFilters, useUrlPages } from '../components/usePages';

const COLUMNS: Column[] = [
  { name: 'Workspace', area: 'name', width: '20%' },
  { name: 'Type', area: 'type', width: '9%' },
  { name: 'Owner', area: 'owner', width: '24%' },
  { name: 'Members', area: 'members', width: '9%', num: true },
  { name: 'Routes', area: 'routes', width: '9%', num: true },
  { name: 'Plan', area: 'plan', width: '17%' },
  { name: 'Created', area: 'created', width: '12%' },
];

/** Every workspace, searchable by name or owner. */
const Workspaces: React.FC = () => {
  const [filter, setFilters] = useFilters();
  const [q, suspended, owner] = [filter('q'), filter('suspended'), filter('owner')];
  const [draft, setDraft] = useState(q);
  useEffect(() => setDraft(q), [q]);

  const { items, error, loading, pager } = useUrlPages(
    (cursor) => api.workspaces({ q, suspended, owner_id: owner, cursor }),
    [q, suspended, owner]
  );

  const clearFilters = () => {
    setDraft('');
    setFilters({ q: '', suspended: '' });
  };

  return (
    <>
      <PageHeader title="Workspaces" subtitle="Find a workspace, its members and its links." />

      <Toolbar
        onSearch={() => setFilters({ q: draft.trim() })}
        onClear={q || suspended ? clearFilters : undefined}
      >
        <input
          className="list-search"
          type="search"
          aria-label="Search by workspace or owner email"
          placeholder="Workspace or owner email"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
        />
        <select aria-label="Plan suspension" value={suspended} onChange={(e) => setFilters({ suspended: e.target.value })}>
          <option value="">Suspended or not</option>
          <option value="true">Suspended by plan</option>
          <option value="false">Not suspended</option>
        </select>
      </Toolbar>

      {owner && (
        <FilterNote action="Show every owner" onRemove={() => setFilters({ owner: '' })}>
          Owned by <Link to={`/users/${encodeURIComponent(owner)}`}>{items?.[0]?.owner_email ?? owner}</Link>
        </FilterNote>
      )}

      <LoadState error={error} loading={loading && !items} />
      {items && items.length === 0 && <NoMatch text="No workspaces match." />}
      {items && items.length > 0 && (
        <LedgerTable
          opens
          columns={COLUMNS}
          pairs={['minmax(0, 1.2fr) minmax(0, 1.8fr) minmax(0, 0.8fr) minmax(0, 0.9fr)', 'name owner members created', 'type plan routes created']}
        >
          {items.map((w) => (
            <Row key={w.id}>
              <Cell area="name">
                <Link className="ledger-name" to={`/workspaces/${w.id}`}>
                  {w.name}
                </Link>
              </Cell>
              <Cell area="type" label="Type">{w.type}</Cell>
              <Cell area="owner" label="Owner" wide>
                <OwnerLink of={w} none="No owner" />
              </Cell>
              <Cell area="members" label="Members" num>{w.members.toLocaleString()}</Cell>
              <Cell area="routes" label="Routes" num>{w.routes.toLocaleString()}</Cell>
              <Cell area="plan" label="Plan" wide={w.plan_suspended}>{w.plan_suspended ? <PlanSuspended /> : <None />}</Cell>
              <Cell area="created" label="Created" className="muted">{new Date(w.created_at).toLocaleDateString()}</Cell>
            </Row>
          ))}
        </LedgerTable>
      )}
      <Pager label="Workspaces" {...pager} />
    </>
  );
};

export default Workspaces;
