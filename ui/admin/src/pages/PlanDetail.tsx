import React, { useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router-dom';
import { AlertCircle, ArrowLeft, CheckCircle2, CreditCard, Settings } from 'lucide-react';
import { AdminPlan, api, count, errorMessage, isConflict, PlanInput } from '../api';
import AuditHistory from '../components/AuditHistory';
import ConfirmDialog from '../components/ConfirmDialog';
import PlanFields from '../components/PlanFields';
import SavePlanDialog, { editChanges } from '../components/SavePlanDialog';
import { useLoad } from '../components/useLoad';
import { fromDraft, toDraft } from '../planDraft';
import { PlanBadges } from './Plans';

type Edit = Omit<PlanInput, 'isDefault'>;
type Message = { error?: string; ok?: string };

/** Why the plan cannot be deleted; empty when it can. */
function keptBecause(plan: AdminPlan): string[] {
  return [
    ...(plan.isDefault ? ['it is the default plan'] : []),
    ...(plan.users > 0 ? [`${count(plan.users, 'user')} ${plan.users === 1 ? 'is' : 'are'} on it`] : []),
    ...(plan.linkedToPayment ? ['it is linked to a payment product'] : []),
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
      await api.updatePlan(plan.id, { ...input, updatedAt: plan.updatedAt });
      onChanged({ ok });
    } catch (err) {
      if (!isConflict(err)) throw err;
      onChanged({ error: 'Nothing was saved: the plan was changed since you opened it. It is shown as it is now.' });
    }
  };

  return (
    <>
      <form className="panel" onSubmit={review} aria-label="Plan" noValidate>
        <div className="panel-header">
          <div className="panel-header-title">
            <CreditCard size={16} className="panel-header-icon" aria-hidden="true" />
            <h2>Details</h2>
          </div>
        </div>
        <div className="panel-body">
          <PlanFields draft={draft} onChange={setDraft} />
          <div className="actions">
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
      </form>

      <section className="panel" aria-labelledby="manage-title">
        <div className="panel-header">
          <div className="panel-header-title">
            <Settings size={16} className="panel-header-icon" aria-hidden="true" />
            <h2 id="manage-title">Default and deletion</h2>
          </div>
        </div>
        <div className="panel-body">
          <div className="access-row">
            <div>
              <p className="cell-primary">{plan.isDefault ? 'This is the default plan.' : 'Not the default plan.'}</p>
              <p className="muted small">
                {plan.isDefault
                  ? 'New users, and users whose subscription ends, get it. To change that, make another plan the default.'
                  : typed
                    ? 'Save or undo your changes before making it the default.'
                    : 'New users, and users whose subscription ends, get the default plan.'}
              </p>
            </div>
            {!plan.isDefault && (
              <button type="button" className="btn" disabled={typed} onClick={() => setDialog({ kind: 'default' })}>
                Make default
              </button>
            )}
          </div>
          <div className="access-row">
            <div>
              <p className="cell-primary">{kept.length > 0 ? 'Cannot be deleted.' : 'Nobody is on this plan.'}</p>
              {kept.length > 0 && <p className="muted small">Because {kept.join(' and ')}.</p>}
            </div>
            {kept.length === 0 && (
              <button type="button" className="btn btn-danger" onClick={() => setDialog({ kind: 'delete' })}>
                Delete plan
              </button>
            )}
          </div>
        </div>
      </section>

      {dialog?.kind === 'save' && (
        <SavePlanDialog
          plan={plan}
          edit={dialog.edit}
          onConfirm={() => store({ ...dialog.edit, isDefault: plan.isDefault }, 'Plan saved')}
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
              { key: plan.key, name: plan.name, price: plan.price, entitlements: plan.entitlements, isDefault: true },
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
    <>
      <div>
        <Link to="/plans" className="back-link">
          <ArrowLeft size={14} aria-hidden="true" /> Plans
        </Link>
        {plan && (
          <div className="page-header-main">
            <div className="detail-title-row">
              <h1>{plan.name}</h1>
              <PlanBadges plan={plan} />
            </div>
            <div className="meta-strip">
              <Link to={`/users?plan=${plan.id}`}>{count(plan.users, 'user')}</Link>
            </div>
          </div>
        )}
      </div>

      {(error ?? message.error) && (
        <div className="alert alert-error" role="alert">
          <AlertCircle size={16} aria-hidden="true" />
          <span>{error ?? message.error}</span>
        </div>
      )}
      {message.ok && (
        <div className="alert alert-ok" role="status">
          <CheckCircle2 size={16} aria-hidden="true" />
          <span>{message.ok}</span>
        </div>
      )}
      {!plan && !error && (
        <div className="loading-state">
          <span className="spinner" aria-hidden="true" />
          <span>Loading…</span>
        </div>
      )}
      {plan && (
        <>
          <PlanEditor
            key={`${plan.id} ${plan.updatedAt}`}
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
    </>
  );
};

export default PlanDetail;
