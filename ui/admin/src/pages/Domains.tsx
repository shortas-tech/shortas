import React, { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { Globe, Search, X } from 'lucide-react';
import { api, DnsStatus } from '../api';
import DnsBadge from '../components/DnsBadge';
import OwnerLink from '../components/OwnerLink';
import Pager from '../components/Pager';
import { LoadState, NoMatch, PlanSuspended } from '../components/States';
import { useFilters, useUrlPages } from '../components/usePages';
import { DNS_LABELS, dnsReason } from '../dns';

const STATUSES = Object.keys(DNS_LABELS) as DnsStatus[];

/** Every domain, shared ones included, searchable by name or owner. */
const Domains: React.FC = () => {
  const [filter, setFilters] = useFilters();
  const [q, suspended, owner] = [filter('q'), filter('suspended'), filter('owner')];
  const status = filter('status') as DnsStatus | '';
  const [draft, setDraft] = useState(q);
  useEffect(() => setDraft(q), [q]);

  const { items, error, loading, pager } = useUrlPages(
    (cursor) => api.domains({ q, status, suspended, owner, cursor }),
    [q, status, suspended, owner]
  );

  return (
    <>
      <div className="page-header">
        <div className="page-header-main">
          <h1>Domains</h1>
          <p className="page-subtitle">Find a domain and see whether its DNS, plan or owner is a problem.</p>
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
              aria-label="Search by domain or owner email"
              placeholder="Domain or owner email"
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
            />
          </div>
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
          <button type="submit" className="btn btn-primary">
            Search
          </button>
          {(q || status || suspended) && (
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => {
                setDraft('');
                setFilters({ q: '', status: '', suspended: '' });
              }}
            >
              <X size={14} aria-hidden="true" /> Clear
            </button>
          )}
        </form>
      </div>

      {owner && (
        <div className="filter-banner">
          <span>
            Owned by <Link to={`/users/${encodeURIComponent(owner)}`}>{items?.[0]?.ownerEmail ?? owner}</Link>
          </span>
          <span className="meta-dot">·</span>
          <button type="button" className="btn btn-link" onClick={() => setFilters({ owner: '' })}>
            Show every owner
          </button>
        </div>
      )}

      <LoadState error={error} loading={loading && !items} />
      {items && items.length === 0 && <NoMatch icon={Globe} text="No domains match." />}
      {items && items.length > 0 && (
        <div className="table-card">
          <div className="table-scroll">
            <table className="table-cards">
              <thead>
                <tr>
                  <th>Domain</th>
                  <th>DNS</th>
                  <th>Plan</th>
                  <th>Owner</th>
                  <th className="num">Routes</th>
                  <th>Added</th>
                </tr>
              </thead>
              <tbody>
                {items.map((d) => (
                  <tr key={d.id}>
                    <td className="cell-break cell-url">
                      <Link className="cell-primary" to={`/domains/${d.id}`}>
                        {d.name}
                      </Link>
                    </td>
                    <td data-label="DNS">
                      <div className="cell-stack">
                        <div className="cell-row">
                          <DnsBadge status={d.dnsStatus} />
                        </div>
                        {d.dnsStatus === 'failed' && d.dnsReason && (
                          <span className="muted small">{dnsReason(d.dnsReason)}</span>
                        )}
                      </div>
                    </td>
                    <td data-label="Plan">{d.planSuspended ? <PlanSuspended /> : <span className="muted">—</span>}</td>
                    <td data-label="Owner" className="cell-break">
                      <OwnerLink of={d} />
                    </td>
                    <td data-label="Routes" className="num">{d.routes.toLocaleString()}</td>
                    <td data-label="Added" className="nowrap muted small">{new Date(d.createdAt).toLocaleDateString()}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
      <Pager label="Domains" {...pager} />
    </>
  );
};

export default Domains;
