import React, { useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router-dom';
import { AdminPlan, api, count, errorMessage, isConflict, PlanInput } from '../api';
import AuditHistory from '../components/AuditHistory';
import ConfirmDialog from '../components/ConfirmDialog';
import LedgerSection from '../components/LedgerSection';
import Notice from '../components/Notice';
import PageHeader from '../components/PageHeader';
import PlanFields from '../components/PlanFields';
import SavePlanDialog, { editChanges } from '../components/SavePlanDialog';
import { LoadState } from '../components/States';
import { useLoad } from '../components/useLoad';
import { fromDraft, toDraft } from '../planDraft';
import { PlanBadges } from './Plans';

type Edit = Omit<PlanInput, 'is_default'>;
type Message = { error?: string; ok?: string };

/** Why the plan cannot be deleted; empty when it can. */
function keptBecause(plan: AdminPlan): string[] {
  return [
    ...(plan.is_default ? ['it is the default plan'] : []),
    ...(plan.users > 0 ? [`${count(plan.users, 'user')} ${plan.users === 1 ? 'is' : 'are'} on it`] : []),
    ...(plan.linked_to_payment ? ['it is linked to a payment product'] : []),
  ];
}

interface EditorProps {
  plan: AdminPlan;
  /** Shows the message with the plan as it is now. */
  onChanged: (message: Message) => void;
  onMessage: (message: Message) => void;
}

/** The form and actions for one version of a plan; a new version starts over. */
const PlanEditor: React.FC<EditorProps> = ({ plan, onChanged, onMessage }) => {
  const navigate = useNavigate();
  const [saved] = useState(() => toDraft(plan));
  const [draft, setDraft] = useState(saved);
  const [dialog, setDialog] = useState<{ kind: 'save'; edit: Edit } | { kind: 'default' | 'delete' } | null>(null);
  const close = () => setDialog(null);
  const kept = keptBecause(plan);
  const typed = JSON.stringify(draft) !== JSON.stringify(saved);

  const review = (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const edit = fromDraft(draft);
      if (editChanges(plan, edit).length === 0) {
        onMessage({ ok: 'Nothing to save: no value was changed.' });
        return;
      }
      onMessage({});
      setDialog({ kind: 'save', edit });
    } catch (err) {
      onMessage({ error: errorMessage(err) });
    }
  };

  const store = async (input: PlanInput, ok: string) => {
    try {
      await api.updatePlan(plan.id, { ...input, updated_at: plan.updated_at });
      onChanged({ ok });
    } catch (err) {
      if (!isConflict(err)) throw err;
      onChanged({ error: 'Nothing was saved: the plan was changed since you opened it. It is shown as it is now.' });
    }
  };

  return (
    <>
      <form onSubmit={review} aria-label="Plan" noValidate>
        <LedgerSection id="details-title" title="Details">
          <div className="ledger-body">
            <PlanFields draft={draft} onChange={setDraft} />
            <div className="form-buttons">
              <button type="submit" className="btn btn-primary">
                Review and save
              </button>
              {typed && (
                <button type="button" className="btn" onClick={() => setDraft(saved)}>
                  Undo changes
                </button>
              )}
            </div>
          </div>
        </LedgerSection>
      </form>

      <LedgerSection id="manage-title" title="Default and deletion">
        <div className="ledger-row">
          <div className="ledger-row-main">
            <p>{plan.is_default ? 'This is the default plan.' : 'Not the default plan.'}</p>
            <p className="ledger-detail">
              {plan.is_default
                ? 'New users, and users whose subscription ends, get it. To change that, make another plan the default.'
                : typed
                  ? 'Save or undo your changes before making it the default.'
                  : 'New users, and users whose subscription ends, get the default plan.'}
            </p>
          </div>
          {!plan.is_default && (
            <button type="button" className="btn" disabled={typed} onClick={() => setDialog({ kind: 'default' })}>
              Make default
            </button>
          )}
        </div>
        <div className="ledger-row">
          <div className="ledger-row-main">
            <p>{kept.length > 0 ? 'Cannot be deleted.' : 'Nobody is on this plan.'}</p>
            {kept.length > 0 && <p className="ledger-detail">Because {kept.join(' and ')}.</p>}
          </div>
          {kept.length === 0 && (
            <button type="button" className="btn btn-danger-outline" onClick={() => setDialog({ kind: 'delete' })}>
              Delete plan
            </button>
          )}
        </div>
      </LedgerSection>

      {dialog?.kind === 'save' && (
        <SavePlanDialog
          plan={plan}
          edit={dialog.edit}
          onConfirm={() => store({ ...dialog.edit, is_default: plan.is_default }, 'Plan saved')}
          onClose={close}
        />
      )}
      {dialog?.kind === 'default' && (
        <ConfirmDialog
          title={`Make ${plan.name} the default plan`}
          consequence="New users, and users whose subscription ends, get this plan from now on. Everyone stays on the plan they have."
          action="Make default"
          onConfirm={() =>
            store(
              { key: plan.key, name: plan.name, price: plan.price, entitlements: plan.entitlements, is_default: true },
              `${plan.name} is the default plan`
            )
          }
          onClose={close}
        />
      )}
      {dialog?.kind === 'delete' && (
        <ConfirmDialog
          title={`Delete ${plan.name}`}
          consequence="Nobody is on this plan. Deleting it cannot be undone."
          action="Delete plan"
          danger
          onConfirm={async () => {
            await api.deletePlan(plan.id);
            navigate('/plans', { replace: true });
          }}
          onClose={close}
        />
      )}
    </>
  );
};

/** One plan: its values, whether it is the default, and its history. */
const PlanDetail: React.FC = () => {
  const { planId = '' } = useParams();
  const [round, setRound] = useState(0);
  const { data: plan, error } = useLoad(() => api.plan(planId), [planId, round]);
  const [message, setMessage] = useState<Message>({});

  return (
    <div className="page-narrow">
      <PageHeader
        title={plan?.name ?? 'Plan'}
        back={{ to: '/plans', label: 'Plans' }}
        labels={plan && <PlanBadges plan={plan} />}
        facts={plan ? [<Link to={`/users?plan=${plan.id}`}>{count(plan.users, 'user')}</Link>] : undefined}
      />

      {message.error && !error && (
        <Notice tone="bad" role="alert">
          {message.error}
        </Notice>
      )}
      {message.ok && (
        <Notice tone="good" role="status">
          {message.ok}
        </Notice>
      )}
      <LoadState error={error} loading={!plan} />
      {plan && (
        <>
          <PlanEditor
            key={`${plan.id} ${plan.updated_at}`}
            plan={plan}
            onMessage={setMessage}
            onChanged={(m) => {
              setMessage(m);
              setRound((r) => r + 1);
            }}
          />
          <AuditHistory targetType="plan" targetId={plan.id} refreshKey={round} />
        </>
      )}
    </div>
  );
};

export default PlanDetail;
