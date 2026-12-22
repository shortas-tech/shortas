import React, { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { Layers, Search, X } from 'lucide-react';
import { api } from '../api';
import OwnerLink from '../components/OwnerLink';
import Pager from '../components/Pager';
import { LoadState, NoMatch, PlanSuspended } from '../components/States';
import { useFilters, useUrlPages } from '../components/usePages';

/** Every workspace, searchable by name or owner. */
const Workspaces: React.FC = () => {
  const [filter, setFilters] = useFilters();
  const [q, suspended, owner] = [filter('q'), filter('suspended'), filter('owner')];
  const [draft, setDraft] = useState(q);
  useEffect(() => setDraft(q), [q]);

  const { items, error, loading, pager } = useUrlPages(
    (cursor) => api.workspaces({ q, suspended, owner, cursor }),
    [q, suspended, owner]
  );

  return (
    <>
      <div className="page-header">
        <div className="page-header-main">
          <h1>Workspaces</h1>
          <p className="page-subtitle">Find a workspace, its members and its links.</p>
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
              aria-label="Search by workspace or owner email"
              placeholder="Workspace or owner email"
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
            />
          </div>
          <select aria-label="Plan suspension" value={suspended} onChange={(e) => setFilters({ suspended: e.target.value })}>
            <option value="">Suspended or not</option>
            <option value="true">Suspended by plan</option>
            <option value="false">Not suspended</option>
          </select>
          <button type="submit" className="btn btn-primary">
            Search
          </button>
          {(q || suspended) && (
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => {
                setDraft('');
                setFilters({ q: '', suspended: '' });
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
      {items && items.length === 0 && <NoMatch icon={Layers} text="No workspaces match." />}
      {items && items.length > 0 && (
        <div className="table-card">
          <div className="table-scroll">
            <table className="table-cards">
              <thead>
                <tr>
                  <th>Workspace</th>
                  <th>Type</th>
                  <th>Owner</th>
                  <th className="num">Members</th>
                  <th className="num">Routes</th>
                  <th>Plan</th>
                  <th>Created</th>
                </tr>
              </thead>
              <tbody>
                {items.map((w) => (
                  <tr key={w.id}>
                    <td className="cell-break">
                      <Link className="cell-primary" to={`/workspaces/${w.id}`}>
                        {w.name}
                      </Link>
                    </td>
                    <td data-label="Type">
                      <span className="badge badge-neutral">{w.type}</span>
                    </td>
                    <td data-label="Owner" className="cell-break">
                      <OwnerLink of={w} none="No owner" />
                    </td>
                    <td data-label="Members" className="num">{w.members.toLocaleString()}</td>
                    <td data-label="Routes" className="num">{w.routes.toLocaleString()}</td>
                    <td data-label="Plan">{w.planSuspended ? <PlanSuspended /> : <span className="muted">—</span>}</td>
                    <td data-label="Created" className="nowrap muted small">{new Date(w.createdAt).toLocaleDateString()}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
      <Pager label="Workspaces" {...pager} />
    </>
  );
};

export default Workspaces;
