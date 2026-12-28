import React from 'react';
import { Link } from 'react-router-dom';
import { api, AuditEntry, Plan } from '../api';
import { describeChange } from '../auditChange';
import { ACTION_LABELS, ChangeLines, formatTime } from '../components/AuditHistory';
import { AddressLink } from '../components/Address';
import LedgerTable, { Cell, Column, None, Row } from '../components/LedgerTable';
import { FilterNote, Toolbar } from '../components/ListParts';
import PageHeader from '../components/PageHeader';
import Pager from '../components/Pager';
import { LoadState, NoMatch } from '../components/States';
import { useLoad } from '../components/useLoad';
import { useFilters, useUrlPages } from '../components/usePages';

/** The target by name, linked while it exists; by id once it is gone. */
const target = (e: AuditEntry, plans: Plan[] | null) => {
  if (!e.target_label) {
    return (
      <span className="muted">
        {e.target_type} {e.target_id}
      </span>
    );
  }
  if (e.target_type === 'user') return <Link to={`/users/${encodeURIComponent(e.target_id)}`}>{e.target_label}</Link>;
  if (e.target_type === 'route')
    return (
      <AddressLink to={`/routes/${e.target_id}`}>{e.target_label}</AddressLink>
    );
  // A deleted plan keeps its name.
  if (plans?.some((p) => p.id === e.target_id)) return <Link to={`/plans/${e.target_id}`}>{e.target_label}</Link>;
  return <span>{e.target_label}</span>;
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

const COLUMNS: Column[] = [
  { name: 'When', area: 'when', width: '16%' },
  { name: 'Administrator', area: 'actor', width: '16%' },
  { name: 'Action', area: 'action', width: '12%' },
  { name: 'Target', area: 'target', width: '21%' },
  { name: 'Reason', area: 'reason', width: '17%' },
  { name: 'Change', area: 'change', width: '18%' },
];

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
    (cursor) => api.audit({ actor_id: actor, action, target_type: targetType, from: dayStart(from), to: nextDay(to), cursor }),
    [actor, action, targetType, from, to]
  );

  const hasFilters = Boolean(action || targetType || from || to);
  const clearFilters = () => setFilters({ action: '', targetType: '', from: '', to: '' });

  return (
    <>
      <PageHeader title="Audit log" subtitle="Immutable history of administrator changes across plans, users, and routes." />

      <Toolbar onClear={hasFilters ? clearFilters : undefined}>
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
          <span>From</span> <input type="date" value={from} onChange={(e) => setFilters({ from: e.target.value })} />
        </label>
        <label className="date-field">
          <span>To</span> <input type="date" value={to} onChange={(e) => setFilters({ to: e.target.value })} />
        </label>
      </Toolbar>

      {actor && (
        <FilterNote role="status" action="Show every administrator" onRemove={() => setFilters({ actor: '' })}>
          Changes by {entries?.[0]?.actor_email ?? actor}
        </FilterNote>
      )}

      <LoadState error={error} loading={loading && !entries} />
      {entries && entries.length === 0 && <NoMatch text="No changes match." />}
      {entries && entries.length > 0 && (
        <LedgerTable
          opens
          columns={COLUMNS}
          pairs={['minmax(0, 1.1fr) minmax(0, 1.4fr) minmax(0, 1.4fr)', 'when action reason', 'actor target change']}
        >
          {entries.map((e) => (
            <Row key={e.id}>
              <Cell area="when" label="When" className="muted">{formatTime(e.at)}</Cell>
              <Cell area="actor" label="Administrator" wide>
                <button
                  type="button"
                  className="link-btn"
                  title="Show only this administrator's changes"
                  onClick={() => setFilters({ actor: e.actor_id })}
                >
                  {e.actor_email ?? e.actor_id}
                </button>
              </Cell>
              <Cell area="action" label="Action" wide className="strong">{ACTION_LABELS[e.action] ?? e.action}</Cell>
              <Cell area="target" label="Target" wide>{target(e, plans.data)}</Cell>
              <Cell area="reason" label="Reason" wide>{e.reason ?? <None />}</Cell>
              <Cell area="change" label="Change" wide>
                {describeChange(e).length > 0 ? <ChangeLines entry={e} plans={plans.data} /> : <None />}
              </Cell>
            </Row>
          ))}
        </LedgerTable>
      )}
      <Pager label="Audit log" {...pager} />
    </>
  );
};

export default Audit;
