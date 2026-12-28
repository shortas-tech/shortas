import React from 'react';
import { AdminRoute, api, errorMessage, Finding, RouteSafety, shortUrl } from '../api';
import { threatName } from '../threats';
import Address from './Address';
import ReasonDialog from './ReasonDialog';
import StatusLabel from './StatusLabel';

const time = (at: string) => new Date(at).toLocaleString();

/** What the last check found; nothing if it passed. Decisions are made on this. */
export const flagged = (r: Pick<AdminRoute, 'safety'>): Finding[] =>
  r.safety && !r.safety.cleared_at ? r.safety.findings : [];

/**
 * Flagged addresses with their threat types. Plain text, never links, so that
 * nobody opens one by accident.
 */
const Findings: React.FC<{ findings: Finding[]; past?: boolean }> = ({ findings, past }) => {
  const urls = Array.from(new Set(findings.map((f) => f.url)));
  return (
    <ul className="findings">
      {urls.map((url) => (
        <li key={url}>
          <Address className={past ? 'muted' : undefined}>{url}</Address>
          {findings
            .filter((f) => f.url === url)
            .map((f) => (
              <StatusLabel key={f.threat} tone={past ? undefined : 'bad'}>
                {threatName(f.threat)}
              </StatusLabel>
            ))}
        </li>
      ))}
    </ul>
  );
};

/** What is flagged, or was. */
export const Evidence: React.FC<{ safety?: RouteSafety | null }> = ({ safety }) => {
  const findings = safety?.findings ?? [];
  const cleared = safety?.cleared_at;
  return (
    <div className={cleared ? 'evidence cleared' : 'evidence'}>
      {cleared && (
        <p className="evidence-head">
          <StatusLabel tone="good">No longer flagged</StatusLabel>{' '}
          <span>
            since {time(cleared)}
            {findings.length > 0 && '. Flagged before:'}
          </span>
        </p>
      )}
      {!cleared && findings.length > 0 && (
        <p className="evidence-head">
          {new Set(findings.map((f) => f.url)).size === 1 ? 'Flagged address' : 'Flagged addresses'}
        </p>
      )}
      {findings.length > 0 && <Findings findings={findings} past={!!cleared} />}
      {findings.length === 0 && !cleared && (
        <p className="muted">Not known: blocked before flagged addresses were recorded.</p>
      )}
    </div>
  );
};

/** Since when it is flagged and when it was last checked; null when neither is known. */
export const checkTimes = (safety?: RouteSafety | null): string | null =>
  [
    safety?.flagged_since && !safety.cleared_at && `Flagged since ${time(safety.flagged_since)}`,
    safety?.last_checked_at && `Last checked ${time(safety.last_checked_at)}`,
  ]
    .filter(Boolean)
    .join('. ') || null;

/** What lifting the route's blocks does, and what still stops it after. */
export function unblockConsequence(r: AdminRoute): string {
  const safety = r.safety_blocked ?? r.status === 'safety';
  const plan = r.plan_suspended ?? r.status === 'plan';
  const lifted = [r.admin_blocked_at && "the administrator's block", safety && 'the safety block'].filter(Boolean);
  const rest = [
    r.owner_blocked && 'The route stays stopped until its Owner is unblocked.',
    plan && 'The route stays suspended by plan.',
  ].filter(Boolean);
  const approval = !safety
    ? []
    : flagged(r).length > 0
      ? ['The addresses below are approved for this route although they are flagged. Another flagged address or threat blocks it again.']
      : r.safety?.cleared_at
        ? ['Nothing is flagged any more. A check that finds a threat blocks it again.']
        : ['What was flagged is not known, so nothing is approved: the next check may block the route again.'];
  return [
    `Lifts ${lifted.join(' and ')}.`,
    ...(rest.length > 0 ? rest : ['The route redirects again within a minute.']),
    ...approval,
  ].join(' ');
}

export type Decision = 'allow' | 'keep';

/** What a decision came to, to show above the reloaded page. */
export interface Outcome {
  ok: boolean;
  text: string;
}

interface DialogProps {
  route: AdminRoute;
  decision: Decision;
  /** Called once it is stored, or refused because the route has changed: load it again. */
  onDone: (outcome: Outcome) => void;
  onClose: () => void;
}

/** Confirms a decision on a safety block, showing exactly what it covers. */
export const DecisionDialog: React.FC<DialogProps> = ({ route, decision, onDone, onClose }) => {
  const url = shortUrl(route);
  const findings = flagged(route);
  const allow = decision === 'allow';
  return (
    <ReasonDialog
      title={allow ? `Allow ${url}` : `Keep ${url} blocked`}
      consequence={
        allow
          ? unblockConsequence(route)
          : `The route stays blocked and leaves the review queue. It returns when a check finds ${
              findings.length > 0 ? 'another address or threat, or none any more' : 'a threat'
            }.`
      }
      action={allow ? 'Allow route' : 'Keep blocked'}
      onConfirm={async (reason) => {
        try {
          if (allow) await api.unblockRoute(route.id, reason, findings);
          else await api.keepBlocked(route.id, reason, findings);
        } catch (e) {
          if ((e as { response?: { status?: number } })?.response?.status !== 409) throw e;
          onDone({ ok: false, text: `Nothing was changed on ${url}. ${errorMessage(e)}.` });
          return;
        }
        onDone({ ok: true, text: allow ? `Allowed ${url}` : `Kept ${url} blocked` });
      }}
      onClose={onClose}
    >
      {findings.length > 0 && (
        <div className="evidence">
          <Findings findings={findings} />
        </div>
      )}
    </ReasonDialog>
  );
};
