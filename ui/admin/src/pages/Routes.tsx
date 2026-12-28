import React, { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { AdminRoute, api, RouteStatus, shortUrl, STATUS_LABELS } from '../api';
import Address, { AddressLink } from '../components/Address';
import LedgerTable, { Cell, Column, None, Row } from '../components/LedgerTable';
import { FilterNote, Toolbar } from '../components/ListParts';
import PageHeader from '../components/PageHeader';
import Pager from '../components/Pager';
import { LoadState, NoMatch } from '../components/States';
import StatusLabel, { Tone } from '../components/StatusLabel';
import { useLoad } from '../components/useLoad';
import { useFilters, useUrlPages } from '../components/usePages';
import { threatName } from '../threats';

const STATUSES = Object.keys(STATUS_LABELS) as RouteStatus[];

const STATUS_TONE: Record<RouteStatus, Tone> = { active: 'good', safety: 'bad', admin: 'bad', plan: 'wait' };

/**
 * A blocked Owner stops their routes with the same status as an
 * administrator's block of the route, but lifting it is a different action.
 */
export const StatusBadge: React.FC<{ route: Pick<AdminRoute, 'status' | 'threat' | 'admin_blocked_at'> }> = ({
  route,
}) => (
  <StatusLabel tone={STATUS_TONE[route.status]}>
    {route.status === 'admin' && !route.admin_blocked_at ? 'Owner blocked' : STATUS_LABELS[route.status]}
    {route.status === 'safety' && route.threat ? `: ${threatName(route.threat)}` : ''}
  </StatusLabel>
);

const COLUMNS: Column[] = [
  { name: 'Short link', area: 'link', width: '22%' },
  { name: 'Destination', area: 'dest', width: '22%' },
  { name: 'Status', area: 'status', width: '15%' },
  { name: 'Workspace', area: 'workspace', width: '11%' },
  { name: 'Owner', area: 'owner', width: '20%' },
  { name: 'Created', area: 'created', width: '10%' },
];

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
    (cursor) => api.routes({ status, owner_id: owner, threat, domain, workspace_id: workspace, allowed: allowed || undefined, q, cursor }),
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
      <PageHeader title="Routes" subtitle="Inspect short links, destination targets, and active moderation blocks." />

      <Toolbar
        onSearch={() => setFilters({ q: draft.trim(), domain: domainDraft.trim() })}
        onClear={hasFilters ? clearFilters : undefined}
      >
        <input
          className="list-search"
          type="search"
          aria-label="Search short URL or destination"
          placeholder="Short URL or destination"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
        />
        <input
          className="list-search"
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
      </Toolbar>

      {owner && (
        <FilterNote action="Show every owner" onRemove={() => setFilters({ owner: '' })}>
          Owned by <Link to={`/users/${encodeURIComponent(owner)}`}>{routes?.[0]?.owner_email ?? owner}</Link>
        </FilterNote>
      )}

      {workspace && (
        <FilterNote action="Show every workspace" onRemove={() => setFilters({ workspace: '' })}>
          In workspace <Link to={`/workspaces/${workspace}`}>{inWorkspace.data?.name ?? workspace}</Link>
        </FilterNote>
      )}

      <LoadState error={error} loading={loading && !routes} />
      {routes && routes.length === 0 && <NoMatch text="No routes match." />}
      {routes && routes.length > 0 && (
        <LedgerTable
          opens
          columns={COLUMNS}
          pairs={['minmax(0, 1.6fr) minmax(0, 1.4fr) minmax(0, 1fr)', 'link workspace status', 'dest owner created']}
        >
          {routes.map((r) => (
            <Row key={r.id}>
              <Cell area="link">
                <AddressLink className="ledger-name" to={`/routes/${r.id}`}>{shortUrl(r)}</AddressLink>
              </Cell>
              <Cell area="dest" label="Destination" wide className="muted">
                {r.dest ? (
                  <span className="clamp" title={r.dest}>
                    <Address>{r.dest}</Address>
                  </span>
                ) : (
                  <None />
                )}
              </Cell>
              <Cell area="status" label="Status" wide>
                <StatusBadge route={r} />
              </Cell>
              <Cell area="workspace" label="Workspace">
                {r.workspace_id ? <Link to={`/workspaces/${r.workspace_id}`}>{r.workspace ?? r.workspace_id}</Link> : <None />}
              </Cell>
              <Cell area="owner" label="Owner">
                {r.owner_id ? (
                  <Link to={`/users/${encodeURIComponent(r.owner_id)}`}>{r.owner_email ?? r.owner_id}</Link>
                ) : (
                  <None />
                )}
              </Cell>
              <Cell area="created" label="Created" className="muted">{new Date(r.created_at).toLocaleDateString()}</Cell>
            </Row>
          ))}
        </LedgerTable>
      )}
      <Pager label="Routes" {...pager} />
    </>
  );
};

export default Routes;
