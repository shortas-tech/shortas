import React, { useState } from 'react';
import { Link, useParams } from 'react-router-dom';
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
import LedgerSection from '../components/LedgerSection';
import LedgerTable, { Cell, Column, None, Row } from '../components/LedgerTable';
import Notice from '../components/Notice';
import PageHeader from '../components/PageHeader';
import Pager from '../components/Pager';
import { LoadState } from '../components/States';
import StatusLabel from '../components/StatusLabel';
import ChangeTable from '../components/ChangeTable';
import ConfirmDialog from '../components/ConfirmDialog';
import ReasonDialog from '../components/ReasonDialog';
import AuditHistory from '../components/AuditHistory';
import { currentUser } from '../config/auth';

type Dialog =
  | { kind: 'block' | 'unblock' }
  | { kind: 'plan'; plan: Plan }
  | { kind: 'grant'; key: EntitlementKey; value: EntitlementValue }
  | { kind: 'ungrant'; key: EntitlementKey };

/** The effective values a plan or grant change alters, before and after. */
const Changes: React.FC<{ changes: ValueChange[] }> = ({ changes }) =>
  changes.length === 0 ? (
    <p className="muted">None of the user's effective values change.</p>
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
  if (name === 'monthly_clicks' && plan.click_usage?.used === null) return <span className="muted">unknown</span>;
  const usage = plan.usage?.[name];
  if (!usage) return <span className="muted">—</span>;
  const limit = plan.entitlements.values[name];
  return (
    <span className="row">
      <span>
        {usage.used.toLocaleString()}
        {typeof limit === 'number' && ` of ${limit.toLocaleString()}`}
      </span>
      {usage.suspended > 0 && <StatusLabel tone="wait">{usage.suspended.toLocaleString()} suspended</StatusLabel>}
    </span>
  );
};

const ENTITLEMENT_COLUMNS: Column[] = ['Feature or limit', 'Plan', 'Grant', 'Effective', 'Used', ''].map((name) => ({ name }));

/** One user: their plan, grants, workspaces, block and history. */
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

  if (user.error || !user.data) return <LoadState error={user.error} loading />;

  const u = user.data;
  const isSelf = currentUser().id === u.id;
  const canBlock = !u.is_admin && !isSelf;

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
      <PageHeader
        title={u.email}
        subtitle={u.name}
        back={{ to: '/users', label: 'Users' }}
        labels={
          <>
            {u.blocked_at ? <StatusLabel tone="bad">Blocked</StatusLabel> : <StatusLabel tone="good">Active</StatusLabel>}
            {u.is_admin && <StatusLabel tone="info">admin</StatusLabel>}
          </>
        }
        facts={[
          `Signed up ${new Date(u.created_at).toLocaleDateString()}`,
          count(u.owned_workspaces, 'owned workspace'),
          <Link to={`/routes?owner=${encodeURIComponent(u.id)}`}>{count(u.routes, 'route')}</Link>,
          <Link to={`/domains?owner=${encodeURIComponent(u.id)}`}>Domains</Link>,
        ]}
      />

      {message.error && (
        <Notice tone="bad" role="alert">
          {message.error}
        </Notice>
      )}
      {message.ok && (
        <Notice key={round} tone="good" role="status" takeFocus={!dialog}>
          {message.ok}
        </Notice>
      )}
      {u.blocked_at && (
        <Notice
          tone="bad"
          action={
            <button type="button" className="btn" onClick={() => setDialog({ kind: 'unblock' })}>
              Unblock user
            </button>
          }
        >
          <strong>
            Blocked {new Date(u.blocked_at).toLocaleString()} by {u.blocked_by_email ?? u.blocked_by}: {u.blocked_reason}
          </strong>
          <p className="small">
            Their routes are served as blocked and the API refuses their requests. They can still sign in.
          </p>
        </Notice>
      )}

      <LedgerSection
        id="plan-title"
        title="Plan and entitlements"
        summary={plan.data?.billing_note}
        controls={
          plan.data && (
            <>
              <label className="field-label" htmlFor="plan-select">
                Plan
              </label>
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
            </>
          )
        }
      >
        {!plan.data && <LoadState error={plan.error} loading={plan.loading} />}
        {plan.data && (
          <LedgerTable columns={ENTITLEMENT_COLUMNS}>
            {ENTITLEMENT_KEYS.map((key) => {
              const grant = plan.data!.grants.find((g) => g.key === key);
              return (
                <Row key={key}>
                  <Cell className="nowrap">
                    <span className="row">
                      <span className="address">{key}</span>
                      <span className="tag">{ENTITLEMENT_KINDS[key]}</span>
                    </span>
                  </Cell>
                  <Cell label="Plan" className="muted">{formatValue(plan.data!.plan.entitlements[key])}</Cell>
                  <Cell label="Grant">{grant ? formatValue(grant.value) : <None />}</Cell>
                  <Cell label="Effective">
                    <strong>{formatValue(plan.data!.entitlements.values[key])}</strong>
                  </Cell>
                  <Cell label="Used">
                    <Used plan={plan.data!} name={key} />
                  </Cell>
                  <Cell num wide>
                    {grant && (
                      <button type="button" className="link-btn danger" onClick={() => setDialog({ kind: 'ungrant', key })}>
                        Remove grant
                      </button>
                    )}
                  </Cell>
                </Row>
              );
            })}
          </LedgerTable>
        )}
        {plan.data && (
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
            <button type="submit" className="btn">
              Grant
            </button>
          </form>
        )}
      </LedgerSection>

      <LedgerSection id="ws-title" title="Owned workspaces" summary={u.workspaces.length}>
        {u.workspaces.length === 0 ? (
          <p className="ledger-empty">None.</p>
        ) : (
          <LedgerTable
            columns={[{ name: 'Workspace' }, { name: 'Type' }, { name: 'Members', num: true }, { name: 'Routes', num: true }]}
          >
            {workspaces.rows.map((w) => (
              <Row key={w.id}>
                <Cell>
                  <Link className="ledger-name" to={`/workspaces/${w.id}`}>
                    {w.name}
                  </Link>
                </Cell>
                <Cell label="Type">{w.type}</Cell>
                <Cell label="Members" num>{w.members.toLocaleString()}</Cell>
                <Cell label="Routes" num>{w.routes.toLocaleString()}</Cell>
              </Row>
            ))}
          </LedgerTable>
        )}
        <Pager label="Owned workspaces" {...workspaces.pager} />
      </LedgerSection>

      <LedgerSection id="block-title" title="Access">
        <div className="ledger-row">
          <div className="ledger-row-main">
            <p>{u.blocked_at ? 'Blocked. See the top of the page.' : 'Not blocked.'}</p>
            {!u.blocked_at && !canBlock && (
              <p className="ledger-detail">
                {isSelf ? 'You cannot block yourself.' : 'System administrators cannot be blocked.'}
              </p>
            )}
          </div>
          {!u.blocked_at && canBlock && (
            <button type="button" className="btn btn-danger-outline" onClick={() => setDialog({ kind: 'block' })}>
              Block user
            </button>
          )}
        </div>
      </LedgerSection>

      <AuditHistory targetType="user" targetId={u.id} refreshKey={round} plans={plans.data} />

      {dialog?.kind === 'block' && (
        <ReasonDialog
          title={`Block ${u.email}`}
          consequence={`${count(u.routes, 'route')} in ${count(
            u.owned_workspaces,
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
          {plan.data.managed_by_billing && (
            <Notice tone="wait">
              {plan.data.billing_note ??
                'Plan is managed by billing: the next subscription event replaces a plan set here.'}
            </Notice>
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
