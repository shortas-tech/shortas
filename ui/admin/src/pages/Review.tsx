import React, { useState } from 'react';
import { Link } from 'react-router-dom';
import { AdminRoute, api, count, shortUrl } from '../api';
import { AddressLink } from '../components/Address';
import LedgerSection from '../components/LedgerSection';
import Notice from '../components/Notice';
import PageHeader from '../components/PageHeader';
import Pager from '../components/Pager';
import { checkTimes, Decision, DecisionDialog, Evidence, Outcome } from '../components/Safety';
import { LoadState, NoMatch } from '../components/States';
import StatusLabel from '../components/StatusLabel';
import { useUrlPages } from '../components/usePages';

/** "5 minutes", "3 hours", "12 days". */
export function elapsed(since: string, now = Date.now()): string {
  const minutes = Math.max(0, Math.floor((now - new Date(since).getTime()) / 60_000));
  if (minutes < 60) return count(minutes, 'minute');
  if (minutes < 48 * 60) return count(Math.floor(minutes / 60), 'hour');
  return count(Math.floor(minutes / 1440), 'day');
}

/** One route: its short link and waiting time, the evidence, then the quiet details. */
const Entry: React.FC<{ route: AdminRoute; onDecide: (decision: Decision) => void }> = ({ route: r, onDecide }) => {
  const url = shortUrl(r);
  const since = r.safety?.waiting_since;
  const times = checkTimes(r.safety);
  return (
    <li className="docket-entry">
      <div className="docket-main">
        <div className="row">
          <AddressLink className="ledger-name" to={`/routes/${r.id}`}>{url}</AddressLink>
          {since && (
            <span className="muted small" title={new Date(since).toLocaleString()}>
              Waiting <strong>{elapsed(since)}</strong>
            </span>
          )}
          {r.plan_suspended && <StatusLabel tone="wait">Also suspended by plan</StatusLabel>}
        </div>
        <Evidence safety={r.safety} />
        <div className="row ledger-detail">
          <span>
            Owner{' '}
            {r.owner_id ? <Link to={`/users/${encodeURIComponent(r.owner_id)}`}>{r.owner_email ?? r.owner_id}</Link> : '—'}
          </span>
          {times && <span>{times}</span>}
        </div>
      </div>
      <div className="docket-actions" role="group" aria-label={`Decision on ${url}`}>
        <button type="button" className="btn" onClick={() => onDecide('allow')}>
          Allow
        </button>
        <button type="button" className="btn" onClick={() => onDecide('keep')}>
          Keep blocked
        </button>
      </div>
    </li>
  );
};

/** Safety blocks that wait for an administrator's decision, longest first. */
const Review: React.FC = () => {
  const [round, setRound] = useState(0);
  const { items: routes, error, loading, pager } = useUrlPages((cursor) => api.reviews({ cursor }), [round]);
  const [deciding, setDeciding] = useState<{ route: AdminRoute; decision: Decision } | null>(null);
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const laterPage = Boolean(pager.first || pager.previous);

  return (
    <>
      <PageHeader title="Review" subtitle="Routes blocked by a safety check that wait for a decision, longest first." />

      {outcome && (
        <Notice
          key={round}
          tone={outcome.ok ? 'good' : 'wait'}
          role={outcome.ok ? 'status' : 'alert'}
          takeFocus={!deciding}
        >
          {outcome.text}
        </Notice>
      )}
      <LoadState error={error} loading={loading && !routes} />
      {routes && routes.length === 0 && (
        <NoMatch text={laterPage ? 'Nothing is left on this page.' : 'Nothing needs review.'} />
      )}
      {routes && routes.length > 0 && (
        <LedgerSection id="waiting-title" title="Waiting for decision">
          <ul className="ledger-rows">
            {routes.map((r) => (
              <Entry key={r.id} route={r} onDecide={(decision) => setDeciding({ route: r, decision })} />
            ))}
          </ul>
        </LedgerSection>
      )}
      <Pager label="Review" {...pager} />

      {deciding && (
        <DecisionDialog
          {...deciding}
          onDone={(result) => {
            setOutcome(result);
            setRound((n) => n + 1);
          }}
          onClose={() => setDeciding(null)}
        />
      )}
    </>
  );
};

export default Review;
