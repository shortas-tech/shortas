import React, { useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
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
      <h1>Audit log</h1>
      {actor && (
        <p className="small" role="status">
          Changes by {entries[0]?.actorEmail ?? actor} ·{' '}
          <button type="button" className="btn btn-link" onClick={() => set('actor', '')}>
            Show every administrator
          </button>
        </p>
      )}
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
        <label>
          From <input type="date" value={from} onChange={(e) => set('from', e.target.value)} />
        </label>
        <label>
          To <input type="date" value={to} onChange={(e) => set('to', e.target.value)} />
        </label>
      </div>

      {page.error && <p className="form-error">{page.error}</p>}
      {page.loading && !page.data && <p className="muted">Loading…</p>}
      {page.data && entries.length === 0 && <p className="muted">No changes match.</p>}
      {entries.length > 0 && (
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
            {entries.map((e) => (
              <tr key={e.id}>
                <td>{formatTime(e.at)}</td>
                <td>
                  <button
                    type="button"
                    className="btn btn-link"
                    title="Show only this administrator's changes"
                    onClick={() => set('actor', e.actorId)}
                  >
                    {e.actorEmail ?? e.actorId}
                  </button>
                </td>
                <td>{ACTION_LABELS[e.action] ?? e.action}</td>
                <td>{target(e)}</td>
                <td>{e.reason ?? '—'}</td>
                <td className="mono small">{change(e)}</td>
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

export default Audit;
