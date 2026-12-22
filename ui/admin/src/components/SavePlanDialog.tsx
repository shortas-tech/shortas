import React from 'react';
import { AlertCircle } from 'lucide-react';
import { AdminPlan, api, count, formatPrice, formatValue, PlanImpact, PlanInput } from '../api';
import { planChanges } from '../entitlements';
import ChangeTable, { Change } from './ChangeTable';
import ConfirmDialog from './ConfirmDialog';
import { useLoad } from './useLoad';

type Edit = Omit<PlanInput, 'isDefault'>;

/** Everything `edit` changes about `plan`, in words; empty when nothing. */
export function editChanges(plan: AdminPlan, edit: Edit): Change[] {
  const [was, is] = [formatPrice(plan.price), formatPrice(edit.price)];
  return [
    ...(plan.name === edit.name ? [] : [{ label: 'Name', before: plan.name, after: edit.name }]),
    ...(was === is ? [] : [{ label: 'Price', before: was, after: is }]),
    ...planChanges(plan.entitlements, edit.entitlements).map((c) => ({
      label: c.key,
      code: true,
      before: formatValue(c.before),
      after: formatValue(c.after),
    })),
  ];
}

const NOUNS: [keyof PlanImpact['suspends'], string][] = [
  ['routes', 'route'],
  ['domains', 'domain'],
  ['workspaces', 'workspace'],
  ['members', 'member'],
  ['conversions', 'conversion'],
];

const FEATURES = ['conversions', 'mcp'] as const;

const listed = (resources: PlanImpact['suspends']): string =>
  NOUNS.filter(([key]) => resources[key] > 0)
    .map(([key, noun]) => count(resources[key], noun))
    .join(', ');

/** What the impact comes to, one line per effect. */
function effects(impact: PlanImpact): string[] {
  const [suspended, restored] = [listed(impact.suspends), listed(impact.restores)];
  const redirecting = (n: number, one: string, more: string) => `${count(n, 'route')} ${n === 1 ? one : more}`;
  return [
    ...(impact.routesStopping ? [redirecting(impact.routesStopping, 'stops redirecting', 'stop redirecting')] : []),
    ...(impact.routesStarting
      ? [redirecting(impact.routesStarting, 'starts redirecting again', 'start redirecting again')]
      : []),
    ...(suspended ? [`Suspended: ${suspended}`] : []),
    ...(restored ? [`Restored: ${restored}`] : []),
    ...FEATURES.filter((f) => impact.losing[f]).map((f) => `${f} turned off for ${count(impact.losing[f], 'user')}`),
    ...FEATURES.filter((f) => impact.gaining[f]).map((f) => `${f} turned on for ${count(impact.gaining[f], 'user')}`),
  ];
}

const Impact: React.FC<{ impact: PlanImpact }> = ({ impact }) => {
  const lines = effects(impact);
  const harms = impact.routesStopping > 0 || listed(impact.suspends) !== '' || FEATURES.some((f) => impact.losing[f]);
  return (
    <div className={harms ? 'alert alert-warn' : 'alert alert-ok'} role="status">
      <AlertCircle size={16} aria-hidden="true" />
      <div className="alert-content">
        <strong>
          {impact.affectedUsers === 0
            ? `None of the ${count(impact.users, 'user')} on this plan is affected.`
            : `${impact.affectedUsers.toLocaleString()} of ${count(impact.users, 'user')} affected.`}
        </strong>
        {lines.length > 0 && (
          <ul className="impact">
            {lines.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        )}
        <span className="small">As of now. Applied in the background after saving.</span>
      </div>
    </div>
  );
};

interface Props {
  plan: AdminPlan;
  edit: Edit;
  onConfirm: () => Promise<void>;
  onClose: () => void;
}

/**
 * Confirms an edit to a plan with what changes and, if a value does, what
 * that does to the users on it. It cannot be confirmed before that is known.
 */
const SavePlanDialog: React.FC<Props> = ({ plan, edit, onConfirm, onClose }) => {
  const values = planChanges(plan.entitlements, edit.entitlements);
  const needed = values.length > 0;
  const preview = useLoad(async () => (needed ? api.previewPlan(plan.id, edit.entitlements) : null), []);
  const ready = !needed || (preview.data !== null && !preview.loading);
  const clicks = values.find((c) => c.key === 'monthly_clicks');
  const fewerClicks =
    clicks && typeof clicks.after === 'number' && (clicks.before === null || clicks.after < Number(clicks.before));
  const stops = (preview.data?.routesStopping ?? 0) > 0;

  return (
    <ConfirmDialog
      title={`Save ${plan.name}`}
      consequence={
        needed ? 'New values apply to everyone on this plan. Their grants stay.' : 'No user is affected.'
      }
      action="Save plan"
      danger={stops}
      disabled={!ready}
      onConfirm={onConfirm}
      onClose={onClose}
    >
      <ChangeTable heading="Change" changes={editChanges(plan, edit)} />
      {needed && preview.loading && (
        <div className="loading-state" style={{ padding: '0.25rem 0' }}>
          <span className="spinner" aria-hidden="true" />
          <span>Working out who is affected…</span>
        </div>
      )}
      {needed && preview.error && !preview.loading && (
        <div className="alert alert-error" role="alert">
          <AlertCircle size={16} aria-hidden="true" />
          <div className="alert-content">
            <span>Who is affected could not be worked out, so the plan cannot be saved: {preview.error}</span>
            <button type="button" className="btn btn-sm" onClick={preview.reload}>
              Try again
            </button>
          </div>
        </div>
      )}
      {preview.data && !preview.loading && <Impact impact={preview.data} />}
      {fewerClicks && (
        <p className="muted small">
          Users over the new monthly_clicks limit lose analytics but no links. Their number is not known here.
        </p>
      )}
    </ConfirmDialog>
  );
};

export default SavePlanDialog;
