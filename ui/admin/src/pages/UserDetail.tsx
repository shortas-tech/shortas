import React, { useState } from 'react';
import { Link, useParams } from 'react-router-dom';
import {
  api,
  EntitlementKey,
  EntitlementValue,
  ENTITLEMENT_KEYS,
  ENTITLEMENT_KINDS,
  errorMessage,
  formatValue,
  parseGrant,
} from '../api';
import { useLoad } from '../components/useLoad';
import ReasonDialog from '../components/ReasonDialog';
import AuditHistory from '../components/AuditHistory';
import { currentUser } from '../config/keycloak';

/** One user: their block, plan, grants, workspaces and history. */
const UserDetail: React.FC = () => {
  const { userId = '' } = useParams();
  const [round, setRound] = useState(0);
  const user = useLoad(() => api.user(userId), [userId, round]);
  const plan = useLoad(() => api.userPlan(userId), [userId, round]);
  const plans = useLoad(api.plans, []);
  const [dialog, setDialog] = useState<'block' | 'unblock' | null>(null);
  const [grantKey, setGrantKey] = useState<EntitlementKey>('routes');
  const [grantValue, setGrantValue] = useState('');
  const [message, setMessage] = useState<{ error?: string; ok?: string }>({});
  const refresh = () => setRound((r) => r + 1);

  const act = async (what: () => Promise<void>, ok: string) => {
    setMessage({});
    try {
      await what();
      setMessage({ ok });
      refresh();
    } catch (e) {
      setMessage({ error: errorMessage(e) });
    }
  };

  if (user.error) return <p className="form-error">{user.error}</p>;
  if (!user.data) return <p className="muted">Loading…</p>;
  const u = user.data;
  const isSelf = currentUser().id === u.id;
  const canBlock = !u.isAdmin && !isSelf;

  const addGrant = (e: React.FormEvent) => {
    e.preventDefault();
    let value: EntitlementValue;
    try {
      value = parseGrant(grantKey, grantValue);
    } catch (err) {
      setMessage({ error: (err as Error).message });
      return;
    }
    act(() => api.setGrant(u.id, grantKey, value), `Granted ${grantKey}: ${formatValue(value)}`).then(() =>
      setGrantValue('')
    );
  };

  return (
    <>
      <p>
        <Link to="/users">← Users</Link>
      </p>
      <h1>
        {u.email} {u.isAdmin && <span className="badge">admin</span>}
      </h1>
      {u.name && <p className="muted">{u.name}</p>}
      <p className="muted small">
        Signed up {new Date(u.createdAt).toLocaleDateString()} · {u.ownedWorkspaces} owned workspaces ·{' '}
        <Link to={`/routes?owner=${encodeURIComponent(u.id)}`}>{u.routes} routes</Link>
      </p>

      {message.error && (
        <p className="form-error" role="alert">
          {message.error}
        </p>
      )}
      {message.ok && (
        <p className="form-ok" role="status">
          {message.ok}
        </p>
      )}

      <section className="panel" aria-labelledby="block-title">
        <h2 id="block-title">Access</h2>
        {u.blockedAt ? (
          <>
            <p className="badge badge-danger">
              Blocked {new Date(u.blockedAt).toLocaleString()} by {u.blockedByEmail ?? u.blockedBy}: {u.blockedReason}
            </p>
            <p className="muted small">
              Their routes are served as blocked and the API refuses their requests. They can still sign in.
            </p>
            <button type="button" className="btn" onClick={() => setDialog('unblock')}>
              Unblock user
            </button>
          </>
        ) : (
          <>
            <p>Not blocked.</p>
            {canBlock ? (
              <button type="button" className="btn btn-danger" onClick={() => setDialog('block')}>
                Block user
              </button>
            ) : (
              <p className="muted small">
                {isSelf ? 'You cannot block yourself.' : 'System administrators cannot be blocked.'}
              </p>
            )}
          </>
        )}
      </section>

      <section className="panel" aria-labelledby="plan-title">
        <h2 id="plan-title">Plan</h2>
        {plan.error && <p className="form-error">{plan.error}</p>}
        {plan.data && (
          <>
            <label htmlFor="plan-select">Plan</label>{' '}
            <select
              id="plan-select"
              value={plan.data.plan.id}
              onChange={(e) => act(() => api.setPlan(u.id, e.target.value), 'Plan changed')}
            >
              {plans.data?.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              )) ?? <option value={plan.data.plan.id}>{plan.data.plan.name}</option>}
            </select>
            {plan.data.billingNote && <p className="muted small">{plan.data.billingNote}</p>}

            <h3>Entitlements</h3>
            <table>
              <thead>
                <tr>
                  <th>Feature or limit</th>
                  <th>Plan</th>
                  <th>Grant</th>
                  <th>Effective</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {ENTITLEMENT_KEYS.map((key) => {
                  const grant = plan.data!.grants.find((g) => g.key === key);
                  return (
                    <tr key={key}>
                      <td>
                        {key} <span className="muted small">{ENTITLEMENT_KINDS[key]}</span>
                      </td>
                      <td>{formatValue(plan.data!.plan.entitlements[key])}</td>
                      <td>{grant ? formatValue(grant.value) : '—'}</td>
                      <td>{formatValue(plan.data!.entitlements.values[key])}</td>
                      <td>
                        {grant && (
                          <button
                            type="button"
                            className="btn btn-link"
                            onClick={() => act(() => api.deleteGrant(u.id, key), `Removed the ${key} grant`)}
                          >
                            Remove grant
                          </button>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>

            <form className="filters" onSubmit={addGrant} aria-label="Grant">
              <select aria-label="Grant key" value={grantKey} onChange={(e) => setGrantKey(e.target.value as EntitlementKey)}>
                {ENTITLEMENT_KEYS.map((k) => (
                  <option key={k} value={k}>
                    {k}
                  </option>
                ))}
              </select>
              <input
                aria-label="Grant value"
                placeholder={ENTITLEMENT_KINDS[grantKey] === 'flag' ? 'true or false' : 'a number, or unlimited'}
                value={grantValue}
                onChange={(e) => setGrantValue(e.target.value)}
              />
              <button type="submit" className="btn btn-primary">
                Grant
              </button>
            </form>
          </>
        )}
      </section>

      <section className="panel" aria-labelledby="ws-title">
        <h2 id="ws-title">Owned workspaces</h2>
        {u.workspaces.length === 0 ? (
          <p className="muted">None.</p>
        ) : (
          <table>
            <thead>
              <tr>
                <th>Workspace</th>
                <th>Type</th>
                <th className="num">Members</th>
                <th className="num">Routes</th>
              </tr>
            </thead>
            <tbody>
              {u.workspaces.map((w) => (
                <tr key={w.id}>
                  <td>{w.name}</td>
                  <td>{w.type}</td>
                  <td className="num">{w.members}</td>
                  <td className="num">{w.routes}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>

      <AuditHistory targetType="user" targetId={u.id} refreshKey={round} />

      {dialog === 'block' && (
        <ReasonDialog
          title={`Block ${u.email}`}
          consequence="Every route in the workspaces they own will be served as blocked within a minute, and the API will refuse their requests. They can still sign in and will be told to contact support."
          action="Block user"
          danger
          onConfirm={async (reason) => {
            await api.blockUser(u.id, reason);
            setMessage({ ok: 'User blocked' });
            refresh();
          }}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog === 'unblock' && (
        <ReasonDialog
          title={`Unblock ${u.email}`}
          consequence="Their access returns and their routes are served by their own status again. Routes blocked by an administrator, a safety check or their plan stay blocked."
          action="Unblock user"
          onConfirm={async (reason) => {
            await api.unblockUser(u.id, reason);
            setMessage({ ok: 'User unblocked' });
            refresh();
          }}
          onClose={() => setDialog(null)}
        />
      )}
    </>
  );
};

export default UserDetail;
