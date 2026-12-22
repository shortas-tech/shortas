import React from 'react';
import { AdminRoute, api, errorMessage, Finding, RouteSafety, shortUrl } from '../api';
import ReasonDialog from './ReasonDialog';

const time = (at: string) => new Date(at).toLocaleString();

/** What the last check found; nothing if it passed. Decisions are made on this. */
export const flagged = (r: Pick<AdminRoute, 'safety'>): Finding[] =>
  r.safety && !r.safety.clearedAt ? r.safety.findings : [];

/**
 * Flagged addresses with their threat types. Plain text, never links, so that
 * nobody opens one by accident.
 */
export const Findings: React.FC<{ findings: Finding[] }> = ({ findings }) => {
  const urls = Array.from(new Set(findings.map((f) => f.url)));
  return (
    <ul className="findings">
      {urls.map((url) => (
        <li key={url}>
          <span className="mono">{url}</span>
          <span className="badge-list">
            {findings
              .filter((f) => f.url === url)
              .map((f) => (
                <span key={f.threat} className="badge badge-danger">
                  {f.threat}
                </span>
              ))}
          </span>
        </li>
      ))}
    </ul>
  );
};

/** What is flagged, or was, and when it was checked. */
export const Evidence: React.FC<{ safety?: RouteSafety | null }> = ({ safety }) => {
  const findings = safety?.findings ?? [];
  return (
    <div className="evidence">
      {safety?.clearedAt && (
        <span>
          <span className="badge badge-ok">No longer flagged</span>{' '}
          <span className="muted small">
            since {time(safety.clearedAt)}
            {findings.length > 0 && '. Flagged before:'}
          </span>
        </span>
      )}
      {findings.length > 0 && <Findings findings={findings} />}
      {findings.length === 0 && !safety?.clearedAt && (
        <span className="muted">Not known: blocked before flagged addresses were recorded.</span>
      )}
      {(safety?.flaggedSince || safety?.lastCheckedAt) && (
        <span className="muted small">
          {[
            safety.flaggedSince && !safety.clearedAt && `Flagged since ${time(safety.flaggedSince)}`,
            safety.lastCheckedAt && `Last checked ${time(safety.lastCheckedAt)}`,
          ]
            .filter(Boolean)
            .join('. ')}
        </span>
      )}
    </div>
  );
};

/** What lifting the route's blocks does, and what still stops it after. */
export function unblockConsequence(r: AdminRoute): string {
  const safety = r.safetyBlocked ?? r.status === 'safety';
  const plan = r.planSuspended ?? r.status === 'plan';
  const lifted = [r.adminBlockedAt && "the administrator's block", safety && 'the safety block'].filter(Boolean);
  const rest = [
    r.ownerBlocked && 'The route stays stopped until its Owner is unblocked.',
    plan && 'The route stays suspended by plan.',
  ].filter(Boolean);
  const approval = !safety
    ? []
    : flagged(r).length > 0
      ? ['The addresses below are approved for this route although they are flagged. Another flagged address or threat blocks it again.']
      : r.safety?.clearedAt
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
      danger={!allow}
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
      {findings.length > 0 && <Findings findings={findings} />}
    </ReasonDialog>
  );
};
