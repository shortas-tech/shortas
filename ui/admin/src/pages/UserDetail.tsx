import React, { useState } from 'react';
import { Link, useParams } from 'react-router-dom';
import {
  AlertCircle,
  ArrowLeft,
  CheckCircle2,
  CreditCard,
  Layers,
  Shield,
  ShieldAlert,
  ShieldCheck,
} from 'lucide-react';
import {
  api,
  count,
  EntitlementKey,
  EntitlementValue,
  ENTITLEMENT_KEYS,
  ENTITLEMENT_KINDS,
  formatValue,
  parseGrant,
  Plan,
  UserPlan,
} from '../api';
import { ValueChange, valueChanges } from '../entitlements';
import { useLoad } from '../components/useLoad';
import { useRows } from '../components/usePages';
import Pager from '../components/Pager';
import { initials } from '../components/Layout';
import ChangeTable from '../components/ChangeTable';
import ConfirmDialog from '../components/ConfirmDialog';
import ReasonDialog from '../components/ReasonDialog';
import AuditHistory from '../components/AuditHistory';
import { currentUser } from '../config/keycloak';

type Dialog =
  | { kind: 'block' | 'unblock' }
  | { kind: 'plan'; plan: Plan }
  | { kind: 'grant'; key: EntitlementKey; value: EntitlementValue }
  | { kind: 'ungrant'; key: EntitlementKey };

/** The effective values a plan or grant change alters, before and after. */
const Changes: React.FC<{ changes: ValueChange[] }> = ({ changes }) =>
  changes.length === 0 ? (
    <p className="muted small">None of the user's effective values change.</p>
  ) : (
    <ChangeTable
      heading="Effective value"
      changes={changes.map((c) => ({
        label: c.key,
        code: true,
        before: formatValue(c.before),
        after: formatValue(c.after),
      }))}
    />
  );

/** How much of a limit is used and how much the plan suspends; only for what is counted per user. */
const Used: React.FC<{ plan: UserPlan; name: EntitlementKey }> = ({ plan, name }) => {
  if (name === 'monthly_clicks' && plan.clickUsage?.used === null) return <span className="muted">unknown</span>;
  const usage = plan.usage?.[name];
  if (!usage) return <span className="muted">—</span>;
  const limit = plan.entitlements.values[name];
  return (
    <span className="cell-row">
      <span>
        {usage.used.toLocaleString()}
        {typeof limit === 'number' && ` of ${limit.toLocaleString()}`}
      </span>
      {usage.suspended > 0 && <span className="badge badge-warn">{usage.suspended.toLocaleString()} suspended</span>}
    </span>
  );
};

/** One user: their block, plan, grants, workspaces and history. */
const UserDetail: React.FC = () => {
  const { userId = '' } = useParams();
  const [round, setRound] = useState(0);
  const user = useLoad(() => api.user(userId), [userId, round]);
  const plan = useLoad(() => api.userPlan(userId), [userId, round]);
  const plans = useLoad(api.plans, []);
  const [dialog, setDialog] = useState<Dialog | null>(null);
  const [grantKey, setGrantKey] = useState<EntitlementKey>('routes');
  const [grantValue, setGrantValue] = useState('');
  const [message, setMessage] = useState<{ error?: string; ok?: string }>({});
  const workspaces = useRows(user.data?.workspaces ?? []);
  const close = () => setDialog(null);
  const done = (ok: string) => {
    setMessage({ ok });
    setRound((r) => r + 1);
  };

  if (user.error) {
    return (
      <div className="alert alert-error" role="alert">
        <AlertCircle size={16} aria-hidden="true" />
        <span>{user.error}</span>
      </div>
    );
  }
  if (!user.data) {
    return (
      <div className="loading-state">
        <span className="spinner" aria-hidden="true" />
        <span>Loading…</span>
      </div>
    );
  }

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
    setMessage({});
    setDialog({ kind: 'grant', key: grantKey, value });
  };

  return (
    <>
      <div>
        <Link to="/users" className="back-link">
          <ArrowLeft size={14} aria-hidden="true" /> Users
        </Link>
        <div className="detail-hero">
          <div className="detail-identity">
            <span className="avatar avatar-light" aria-hidden="true">
              {initials(u.name, u.email)}
            </span>
            <div className="page-header-main">
              <div className="detail-title-row">
                <h1>{u.email}</h1>
                {u.isAdmin && <span className="badge">admin</span>}
                {u.blockedAt ? (
                  <span className="badge badge-danger">
                    <span className="badge-dot" aria-hidden="true" />
                    Blocked
                  </span>
                ) : (
                  <span className="badge badge-ok">
                    <span className="badge-dot" aria-hidden="true" />
                    Active
                  </span>
                )}
              </div>
              {u.name && <p className="page-subtitle">{u.name}</p>}
              <div className="meta-strip">
                <span>Signed up {new Date(u.createdAt).toLocaleDateString()}</span>
                <span className="meta-dot">·</span>
                <span>{count(u.ownedWorkspaces, 'owned workspace')}</span>
                <span className="meta-dot">·</span>
                <Link to={`/routes?owner=${encodeURIComponent(u.id)}`}>{count(u.routes, 'route')}</Link>
                <span className="meta-dot">·</span>
                <Link to={`/domains?owner=${encodeURIComponent(u.id)}`}>Domains</Link>
              </div>
            </div>
          </div>
        </div>
      </div>

      {message.error && (
        <div className="alert alert-error" role="alert">
          <AlertCircle size={16} aria-hidden="true" />
          <span>{message.error}</span>
        </div>
      )}
      {message.ok && (
        <div className="alert alert-ok" role="status">
          <CheckCircle2 size={16} aria-hidden="true" />
          <span>{message.ok}</span>
        </div>
      )}

      <section className="panel" aria-labelledby="block-title">
        <div className="panel-header">
          <div className="panel-header-title">
            <Shield size={16} className="panel-header-icon" aria-hidden="true" />
            <h2 id="block-title">Access</h2>
          </div>
        </div>
        <div className="panel-body">
          {u.blockedAt ? (
            <>
              <div className="alert alert-error">
                <ShieldAlert size={17} aria-hidden="true" />
                <div className="alert-content">
                  <strong>
                    Blocked {new Date(u.blockedAt).toLocaleString()} by {u.blockedByEmail ?? u.blockedBy}:{' '}
                    {u.blockedReason}
                  </strong>
                  <span className="small">
                    Their routes are served as blocked and the API refuses their requests. They can still sign in.
                  </span>
                </div>
              </div>
              <div className="actions">
                <button type="button" className="btn" onClick={() => setDialog({ kind: 'unblock' })}>
                  <ShieldCheck size={15} aria-hidden="true" /> Unblock user
                </button>
              </div>
            </>
          ) : (
            <div className="access-row">
              <div>
                <p className="cell-primary">Not blocked.</p>
                {!canBlock && (
                  <p className="muted small">
                    {isSelf ? 'You cannot block yourself.' : 'System administrators cannot be blocked.'}
                  </p>
                )}
              </div>
              {canBlock && (
                <button type="button" className="btn btn-danger" onClick={() => setDialog({ kind: 'block' })}>
                  <ShieldAlert size={15} aria-hidden="true" /> Block user
                </button>
              )}
            </div>
          )}
        </div>
      </section>

      <section className="panel" aria-labelledby="plan-title">
        <div className="panel-header">
          <div className="panel-header-title">
            <CreditCard size={16} className="panel-header-icon" aria-hidden="true" />
            <h2 id="plan-title">Plan</h2>
          </div>
          {plan.data && <span className="badge badge-neutral">{plan.data.plan.key}</span>}
        </div>
        <div className="panel-body">
          {plan.error && (
            <div className="alert alert-error" role="alert">
              <AlertCircle size={16} aria-hidden="true" />
              <span>{plan.error}</span>
            </div>
          )}
          {plan.data && (
            <>
              <div className="plan-bar">
                <label htmlFor="plan-select">Plan</label>
                <select
                  id="plan-select"
                  value={plan.data.plan.id}
                  onChange={(e) => {
                    const picked = plans.data?.find((p) => p.id === e.target.value);
                    if (picked) setDialog({ kind: 'plan', plan: picked });
                  }}
                >
                  {plans.data?.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name}
                    </option>
                  )) ?? <option value={plan.data.plan.id}>{plan.data.plan.name}</option>}
                </select>
                {plan.data.billingNote && <span className="muted small">{plan.data.billingNote}</span>}
              </div>

              <h3 className="panel-section-title">Entitlements</h3>
              <div className="panel-table-wrap">
                <table className="table-cards">
                  <thead>
                    <tr>
                      <th>Feature or limit</th>
                      <th>Plan</th>
                      <th>Grant</th>
                      <th>Effective</th>
                      <th>Used</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {ENTITLEMENT_KEYS.map((key) => {
                      const grant = plan.data!.grants.find((g) => g.key === key);
                      return (
                        <tr key={key}>
                          <td>
                            <div className="cell-row">
                              <span className="mono cell-primary">{key}</span>
                              <span className="badge badge-neutral">{ENTITLEMENT_KINDS[key]}</span>
                            </div>
                          </td>
                          <td data-label="Plan" className="muted">{formatValue(plan.data!.plan.entitlements[key])}</td>
                          <td data-label="Grant">
                            {grant ? (
                              <span className="badge">{formatValue(grant.value)}</span>
                            ) : (
                              <span className="muted">—</span>
                            )}
                          </td>
                          <td data-label="Effective" className="value-pill">{formatValue(plan.data!.entitlements.values[key])}</td>
                          <td data-label="Used"><Used plan={plan.data!} name={key} /></td>
                          <td className="num">
                            {grant && (
                              <button
                                type="button"
                                className="btn btn-link btn-link-danger"
                                onClick={() => setDialog({ kind: 'ungrant', key })}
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
              </div>

              <form className="grant-form" onSubmit={addGrant} aria-label="Grant">
                <select
                  aria-label="Grant key"
                  value={grantKey}
                  onChange={(e) => setGrantKey(e.target.value as EntitlementKey)}
                >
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
        </div>
      </section>

      <section className="panel" aria-labelledby="ws-title">
        <div className="panel-header">
          <div className="panel-header-title">
            <Layers size={16} className="panel-header-icon" aria-hidden="true" />
            <h2 id="ws-title">Owned workspaces</h2>
          </div>
          <span className="badge badge-neutral">{u.workspaces.length}</span>
        </div>
        {u.workspaces.length === 0 ? (
          <div className="panel-body">
            <p className="muted small">None.</p>
          </div>
        ) : (
          <>
            <div className="table-scroll">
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
                  {workspaces.rows.map((w) => (
                    <tr key={w.id}>
                      <td>
                        <Link className="cell-primary" to={`/workspaces/${w.id}`}>
                          {w.name}
                        </Link>
                      </td>
                      <td>
                        <span className="badge badge-neutral">{w.type}</span>
                      </td>
                      <td className="num">{w.members.toLocaleString()}</td>
                      <td className="num">{w.routes.toLocaleString()}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <Pager label="Owned workspaces" {...workspaces.pager} />
          </>
        )}
      </section>

      <AuditHistory targetType="user" targetId={u.id} refreshKey={round} plans={plans.data} />

      {dialog?.kind === 'block' && (
        <ReasonDialog
          title={`Block ${u.email}`}
          consequence={`${count(u.routes, 'route')} in ${count(
            u.ownedWorkspaces,
            'workspace'
          )} they own will stop redirecting within a minute, and the API will refuse their requests. They can still sign in and will be told to contact support.`}
          action="Block user"
          danger
          onConfirm={async (reason) => {
            await api.blockUser(u.id, reason);
            done('User blocked');
          }}
          onClose={close}
        />
      )}
      {dialog?.kind === 'unblock' && (
        <ReasonDialog
          title={`Unblock ${u.email}`}
          consequence="Their access returns and their routes are served by their own status again. Routes blocked by an administrator, a safety check or their plan stay blocked."
          action="Unblock user"
          onConfirm={async (reason) => {
            await api.unblockUser(u.id, reason);
            done('User unblocked');
          }}
          onClose={close}
        />
      )}
      {dialog?.kind === 'plan' && plan.data && (
        <ConfirmDialog
          title={`Move ${u.email} to ${dialog.plan.name}`}
          consequence={`From ${plan.data.plan.name} to ${dialog.plan.name}. Their grants stay.`}
          action="Change plan"
          onConfirm={async () => {
            await api.setPlan(u.id, dialog.plan.id);
            done('Plan changed');
          }}
          onClose={close}
        >
          <Changes changes={valueChanges(plan.data, { plan: dialog.plan })} />
          {plan.data.managedByBilling && (
            <div className="alert alert-warn">
              <AlertCircle size={16} aria-hidden="true" />
              <span>
                {plan.data.billingNote ??
                  'Plan is managed by billing: the next subscription event replaces a plan set here.'}
              </span>
            </div>
          )}
        </ConfirmDialog>
      )}
      {dialog?.kind === 'grant' && plan.data && (
        <ConfirmDialog
          title={`Grant ${dialog.key} to ${u.email}`}
          consequence={`Sets ${dialog.key} to ${formatValue(dialog.value)} for this user, whatever their plan.`}
          action="Set grant"
          onConfirm={async () => {
            await api.setGrant(u.id, dialog.key, dialog.value);
            setGrantValue('');
            done(`Granted ${dialog.key}: ${formatValue(dialog.value)}`);
          }}
          onClose={close}
        >
          <Changes
            changes={valueChanges(plan.data, {
              grants: [...plan.data.grants.filter((g) => g.key !== dialog.key), { key: dialog.key, value: dialog.value }],
            })}
          />
        </ConfirmDialog>
      )}
      {dialog?.kind === 'ungrant' && plan.data && (
        <ConfirmDialog
          title={`Remove the ${dialog.key} grant of ${u.email}`}
          consequence={`${dialog.key} returns to the value of their plan, ${plan.data.plan.name}.`}
          action="Remove grant"
          danger
          onConfirm={async () => {
            await api.deleteGrant(u.id, dialog.key);
            done(`Removed the ${dialog.key} grant`);
          }}
          onClose={close}
        >
          <Changes
            changes={valueChanges(plan.data, { grants: plan.data.grants.filter((g) => g.key !== dialog.key) })}
          />
        </ConfirmDialog>
      )}
    </>
  );
};

export default UserDetail;
