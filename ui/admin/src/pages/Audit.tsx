import React from 'react';
import { Link } from 'react-router-dom';
import { AlertCircle, ScrollText, X } from 'lucide-react';
import { api, AuditEntry, Plan } from '../api';
import { describeChange } from '../auditChange';
import { ACTION_LABELS, ChangeLines, formatTime } from '../components/AuditHistory';
import Pager from '../components/Pager';
import { useLoad } from '../components/useLoad';
import { useFilters, useUrlPages } from '../components/usePages';

/** The target by name, linked while it exists; by id once it is gone. */
const target = (e: AuditEntry, plans: Plan[] | null) => {
  if (!e.targetLabel) {
    return (
      <span className="muted">
        {e.targetType} {e.targetId}
      </span>
    );
  }
  if (e.targetType === 'user') return <Link to={`/users/${encodeURIComponent(e.targetId)}`}>{e.targetLabel}</Link>;
  if (e.targetType === 'route') return <Link to={`/routes/${e.targetId}`}>{e.targetLabel}</Link>;
  // A deleted plan keeps its name.
  if (plans?.some((p) => p.id === e.targetId)) return <Link to={`/plans/${e.targetId}`}>{e.targetLabel}</Link>;
  return <span>{e.targetLabel}</span>;
};

/** `YYYY-MM-DD` from a date input as the start of that day, local time, in RFC 3339. */
const dayStart = (day: string) => (day ? new Date(`${day}T00:00:00`).toISOString() : '');

/** The start of the day after: the API excludes its `to`, the page includes the day. */
const nextDay = (day: string) => {
  if (!day) return '';
  const d = new Date(`${day}T00:00:00`);
  d.setDate(d.getDate() + 1);
  return d.toISOString();
};

/** Every administrator change, newest first. */
const Audit: React.FC = () => {
  const [filter, setFilters] = useFilters();
  const [actor, action, targetType] = [filter('actor'), filter('action'), filter('targetType')];
  const [from, to] = [filter('from'), filter('to')];

  const plans = useLoad(api.plans, []);
  const {
    items: entries,
    error,
    loading,
    pager,
  } = useUrlPages(
    (cursor) => api.audit({ actor, action, targetType, from: dayStart(from), to: nextDay(to), cursor }),
    [actor, action, targetType, from, to]
  );

  const hasFilters = Boolean(action || targetType || from || to);
  const clearFilters = () => setFilters({ action: '', targetType: '', from: '', to: '' });

  return (
    <>
      <div className="page-header">
        <div className="page-header-main">
          <h1>Audit log</h1>
          <p className="page-subtitle">Immutable history of administrator changes across plans, users, and routes.</p>
        </div>
      </div>

      <div className="filters-card">
        <div className="filters">
          <select aria-label="Action" value={action} onChange={(e) => setFilters({ action: e.target.value })}>
            <option value="">Any action</option>
            {Object.entries(ACTION_LABELS).map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
          <select aria-label="Target" value={targetType} onChange={(e) => setFilters({ targetType: e.target.value })}>
            <option value="">Any target</option>
            <option value="plan">Plans</option>
            <option value="user">Users</option>
            <option value="route">Routes</option>
          </select>
          <label className="date-field">
            From <input type="date" value={from} onChange={(e) => setFilters({ from: e.target.value })} />
          </label>
          <label className="date-field">
            To <input type="date" value={to} onChange={(e) => setFilters({ to: e.target.value })} />
          </label>
          {hasFilters && (
            <button type="button" className="btn btn-sm" onClick={clearFilters}>
              <X size={14} aria-hidden="true" /> Clear
            </button>
          )}
        </div>
      </div>

      {actor && (
        <div className="filter-banner" role="status">
          <span>Changes by {entries?.[0]?.actorEmail ?? actor}</span>
          <span className="meta-dot">·</span>
          <button type="button" className="btn btn-link" onClick={() => setFilters({ actor: '' })}>
            Show every administrator
          </button>
        </div>
      )}

      {error && (
        <div className="alert alert-error" role="alert">
          <AlertCircle size={16} aria-hidden="true" />
          <span>{error}</span>
        </div>
      )}
      {loading && !entries && (
        <div className="loading-state">
          <span className="spinner" aria-hidden="true" />
          <span>Loading…</span>
        </div>
      )}
      {entries && entries.length === 0 && (
        <div className="table-card">
          <div className="empty-state">
            <div className="empty-state-icon" aria-hidden="true">
              <ScrollText size={18} />
            </div>
            <p>No changes match.</p>
          </div>
        </div>
      )}
      {entries && entries.length > 0 && (
        <div className="table-card">
          <div className="table-scroll">
            <table className="table-cards">
              <thead>
                <tr>
                  <th>When</th>
                  <th>Administrator</th>
                  <th>Action</th>
                  <th>Target</th>
                  <th>Reason</th>
                  <th>Change</th>
                </tr>
              </thead>
              <tbody>
                {entries.map((e) => (
                  <tr key={e.id}>
                    <td data-label="When" className="nowrap muted small">{formatTime(e.at)}</td>
                    <td data-label="Administrator" className="cell-break">
                      <button
                        type="button"
                        className="btn btn-link"
                        title="Show only this administrator's changes"
                        onClick={() => setFilters({ actor: e.actorId })}
                      >
                        {e.actorEmail ?? e.actorId}
                      </button>
                    </td>
                    <td data-label="Action" className="nowrap cell-primary">{ACTION_LABELS[e.action] ?? e.action}</td>
                    <td data-label="Target" className="cell-break">{target(e, plans.data)}</td>
                    <td data-label="Reason" className="cell-break">{e.reason ?? <span className="muted">—</span>}</td>
                    <td data-label="Change" className="cell-break">
                      {describeChange(e).length > 0 ? (
                        <ChangeLines entry={e} plans={plans.data} />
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
      <Pager label="Audit log" {...pager} />
    </>
  );
};

export default Audit;
