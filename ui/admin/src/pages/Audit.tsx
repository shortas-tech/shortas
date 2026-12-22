import React, { useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import { AlertCircle, ScrollText, X } from 'lucide-react';
import { api, AuditEntry, errorMessage } from '../api';
import { useLoad } from '../components/useLoad';
import { ACTION_LABELS, change, formatTime } from '../components/AuditHistory';

const target = (e: AuditEntry) => {
  if (e.targetType === 'user') return <Link to={`/users/${encodeURIComponent(e.targetId)}`}>user {e.targetId}</Link>;
  if (e.targetType === 'route') return <Link to={`/routes/${e.targetId}`}>route {e.targetId}</Link>;
  return <span>plan {e.targetId}</span>;
};

/** `YYYY-MM-DD` from a date input as the start of that day, local time, in RFC 3339. */
const dayStart = (day: string) => (day ? new Date(`${day}T00:00:00`).toISOString() : '');

/** Every administrator change, newest first. */
const Audit: React.FC = () => {
  const [search, setSearch] = useSearchParams();
  const actor = search.get('actor') ?? '';
  const action = search.get('action') ?? '';
  const targetType = search.get('targetType') ?? '';
  const from = search.get('from') ?? '';
  const to = search.get('to') ?? '';
  const [more, setMore] = useState<{ items: AuditEntry[]; next?: string | null; error?: string }>({ items: [] });

  // `to` is a day included in the range: the API excludes its bound, so ask up to the next day.
  const nextDay = (day: string) => {
    if (!day) return '';
    const d = new Date(`${day}T00:00:00`);
    d.setDate(d.getDate() + 1);
    return d.toISOString();
  };
  const query = { actor, action, targetType, from: dayStart(from), to: nextDay(to) };
  const page = useLoad(async () => {
    setMore({ items: [] });
    return api.audit(query);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [actor, action, targetType, from, to]);

  const set = (key: string, value: string) => {
    const next = new URLSearchParams(search);
    if (value) next.set(key, value);
    else next.delete(key);
    setSearch(next);
  };

  const hasFilters = Boolean(action || targetType || from || to);
  const clearFilters = () => {
    const next = new URLSearchParams();
    if (actor) next.set('actor', actor);
    setSearch(next);
  };

  const next = more.next !== undefined ? more.next : page.data?.nextCursor;
  const loadMore = async () => {
    if (!next) return;
    try {
      const p = await api.audit({ ...query, cursor: next });
      setMore((m) => ({ items: [...m.items, ...p.items], next: p.nextCursor ?? null }));
    } catch (e) {
      setMore((m) => ({ ...m, error: errorMessage(e) }));
    }
  };
  const entries = [...(page.data?.items ?? []), ...more.items];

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
          <select aria-label="Action" value={action} onChange={(e) => set('action', e.target.value)}>
            <option value="">Any action</option>
            {Object.entries(ACTION_LABELS).map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
          <select aria-label="Target" value={targetType} onChange={(e) => set('targetType', e.target.value)}>
            <option value="">Any target</option>
            <option value="plan">Plans</option>
            <option value="user">Users</option>
            <option value="route">Routes</option>
          </select>
          <label className="date-field">
            From <input type="date" value={from} onChange={(e) => set('from', e.target.value)} />
          </label>
          <label className="date-field">
            To <input type="date" value={to} onChange={(e) => set('to', e.target.value)} />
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
          <span>Changes by {entries[0]?.actorEmail ?? actor}</span>
          <span className="meta-dot">·</span>
          <button type="button" className="btn btn-link" onClick={() => set('actor', '')}>
            Show every administrator
          </button>
        </div>
      )}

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
      {page.data && entries.length === 0 && (
        <div className="table-card">
          <div className="empty-state">
            <div className="empty-state-icon" aria-hidden="true">
              <ScrollText size={18} />
            </div>
            <p>No changes match.</p>
          </div>
        </div>
      )}
      {entries.length > 0 && (
        <div className="table-card">
          <div className="table-scroll">
            <table>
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
                {entries.map((e) => {
                  const diff = change(e);
                  return (
                    <tr key={e.id}>
                      <td className="nowrap muted small">{formatTime(e.at)}</td>
                      <td className="nowrap">
                        <button
                          type="button"
                          className="btn btn-link"
                          title="Show only this administrator's changes"
                          onClick={() => set('actor', e.actorId)}
                        >
                          {e.actorEmail ?? e.actorId}
                        </button>
                      </td>
                      <td className="nowrap cell-primary">{ACTION_LABELS[e.action] ?? e.action}</td>
                      <td className="nowrap">{target(e)}</td>
                      <td>{e.reason ?? <span className="muted">—</span>}</td>
                      <td>{diff ? <span className="diff-chip">{diff}</span> : <span className="muted">—</span>}</td>
                    </tr>
                  );
                })}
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

export default Audit;
