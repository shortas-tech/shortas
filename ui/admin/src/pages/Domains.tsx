import React, { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { api, DnsStatus } from '../api';
import { AddressLink } from '../components/Address';
import DnsBadge from '../components/DnsBadge';
import LedgerTable, { Cell, Column, None, Row } from '../components/LedgerTable';
import { FilterNote, Toolbar } from '../components/ListParts';
import OwnerLink from '../components/OwnerLink';
import PageHeader from '../components/PageHeader';
import Pager from '../components/Pager';
import { LoadState, NoMatch, PlanSuspended } from '../components/States';
import { useFilters, useUrlPages } from '../components/usePages';
import { DNS_LABELS, dnsReason } from '../dns';

const STATUSES = Object.keys(DNS_LABELS) as DnsStatus[];

const COLUMNS: Column[] = [
  { name: 'Domain', area: 'name', width: '22%' },
  { name: 'DNS', area: 'dns', width: '25%' },
  { name: 'Plan', area: 'plan', width: '14%' },
  { name: 'Owner', area: 'owner', width: '20%' },
  { name: 'Routes', area: 'routes', width: '8%', num: true },
  { name: 'Added', area: 'created', width: '11%' },
];

/** Every domain, shared ones included, searchable by name or owner. */
const Domains: React.FC = () => {
  const [filter, setFilters] = useFilters();
  const [q, suspended, owner] = [filter('q'), filter('suspended'), filter('owner')];
  const status = filter('status') as DnsStatus | '';
  const [draft, setDraft] = useState(q);
  useEffect(() => setDraft(q), [q]);

  const { items, error, loading, pager } = useUrlPages(
    (cursor) => api.domains({ q, status, suspended, owner_id: owner, cursor }),
    [q, status, suspended, owner]
  );

  const clearFilters = () => {
    setDraft('');
    setFilters({ q: '', status: '', suspended: '' });
  };

  return (
    <>
      <PageHeader title="Domains" subtitle="Find a domain and see whether its DNS, plan or owner is a problem." />

      <Toolbar
        onSearch={() => setFilters({ q: draft.trim() })}
        onClear={q || status || suspended ? clearFilters : undefined}
      >
        <input
          className="list-search"
          type="search"
          aria-label="Search by domain or owner email"
          placeholder="Domain or owner email"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
        />
        <select
          aria-label="DNS status"
          value={status}
          onChange={(e) => setFilters({ status: e.target.value })}
        >
          <option value="">Any DNS status</option>
          {STATUSES.map((s) => (
            <option key={s} value={s}>
              {DNS_LABELS[s]}
            </option>
          ))}
        </select>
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
      {items && items.length === 0 && <NoMatch text="No domains match." />}
      {items && items.length > 0 && (
        <LedgerTable
          opens
          columns={COLUMNS}
          pairs={['minmax(0, 1fr) minmax(0, 1fr) minmax(0, 1.2fr)', 'name dns owner', 'created plan routes']}
        >
          {items.map((d) => (
            <Row key={d.id}>
              <Cell area="name">
                <AddressLink className="ledger-name" to={`/domains/${d.id}`}>{d.name}</AddressLink>
              </Cell>
              <Cell area="dns" label="DNS" wide>
                <span className="row">
                  <DnsBadge status={d.dns_status} />
                  {d.dns_status === 'failed' && d.dns_reason && (
                    <span className="ledger-detail">{dnsReason(d.dns_reason)}</span>
                  )}
                </span>
              </Cell>
              <Cell area="plan" label="Plan" wide={d.plan_suspended}>{d.plan_suspended ? <PlanSuspended /> : <None />}</Cell>
              <Cell area="owner" label="Owner" wide>
                <OwnerLink of={d} />
              </Cell>
              <Cell area="routes" label="Routes" num>{d.routes.toLocaleString()}</Cell>
              <Cell area="created" label="Added" className="muted">{new Date(d.created_at).toLocaleDateString()}</Cell>
            </Row>
          ))}
        </LedgerTable>
      )}
      <Pager label="Domains" {...pager} />
    </>
  );
};

export default Domains;
