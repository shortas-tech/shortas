import React, { useState } from 'react';
import { Link } from 'react-router-dom';
import { AlertCircle, CheckCircle2, ShieldCheck } from 'lucide-react';
import { AdminRoute, api, count, shortUrl } from '../api';
import Pager from '../components/Pager';
import { Decision, DecisionDialog, Evidence, Outcome } from '../components/Safety';
import { useUrlPages } from '../components/usePages';

/** "5 minutes", "3 hours", "12 days". */
export function elapsed(since: string, now = Date.now()): string {
  const minutes = Math.max(0, Math.floor((now - new Date(since).getTime()) / 60_000));
  if (minutes < 60) return count(minutes, 'minute');
  if (minutes < 48 * 60) return count(Math.floor(minutes / 60), 'hour');
  return count(Math.floor(minutes / 1440), 'day');
}

/** Safety blocks that wait for an administrator's decision, longest first. */
const Review: React.FC = () => {
  const [round, setRound] = useState(0);
  const { items: routes, error, loading, pager } = useUrlPages((cursor) => api.reviews({ cursor }), [round]);
  const [deciding, setDeciding] = useState<{ route: AdminRoute; decision: Decision } | null>(null);
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const laterPage = Boolean(pager.first || pager.previous);

  return (
    <>
      <div className="page-header">
        <div className="page-header-main">
          <h1>Review</h1>
          <p className="page-subtitle">Routes blocked by a safety check that wait for a decision, longest first.</p>
        </div>
      </div>

      {outcome && (
        <div className={outcome.ok ? 'alert alert-ok' : 'alert alert-warn'} role={outcome.ok ? 'status' : 'alert'}>
          {outcome.ok ? <CheckCircle2 size={16} aria-hidden="true" /> : <AlertCircle size={16} aria-hidden="true" />}
          <span>{outcome.text}</span>
        </div>
      )}
      {error && (
        <div className="alert alert-error" role="alert">
          <AlertCircle size={16} aria-hidden="true" />
          <span>{error}</span>
        </div>
      )}
      {loading && !routes && (
        <div className="loading-state">
          <span className="spinner" aria-hidden="true" />
          <span>Loading…</span>
        </div>
      )}
      {routes && routes.length === 0 && (
        <div className="table-card">
          <div className="empty-state">
            <div className="empty-state-icon" aria-hidden="true">
              <ShieldCheck size={18} />
            </div>
            <p>{laterPage ? 'Nothing is left on this page.' : 'Nothing needs review.'}</p>
          </div>
        </div>
      )}
      {routes && routes.length > 0 && (
        <div className="table-card">
          <div className="table-scroll">
            <table className="table-cards">
              <thead>
                <tr>
                  <th>Short link</th>
                  <th>Flagged addresses</th>
                  <th>Owner</th>
                  <th>Waiting</th>
                  <th>Decision</th>
                </tr>
              </thead>
              <tbody>
                {routes.map((r) => (
                  <tr key={r.id}>
                    <td className="cell-break">
                      <Link className="cell-primary" to={`/routes/${r.id}`}>
                        {shortUrl(r)}
                      </Link>
                      {r.planSuspended && (
                        <div>
                          <span className="badge badge-warn">Also suspended by plan</span>
                        </div>
                      )}
                    </td>
                    <td data-label="Flagged" className="cell-evidence">
                      <Evidence safety={r.safety} />
                    </td>
                    <td data-label="Owner" className="cell-break cell-owner">
                      {r.ownerId ? (
                        <Link to={`/users/${encodeURIComponent(r.ownerId)}`}>{r.ownerEmail ?? r.ownerId}</Link>
                      ) : (
                        <span className="muted">—</span>
                      )}
                    </td>
                    <td data-label="Waiting" className="nowrap">
                      {r.safety?.waitingSince ? (
                        <span title={new Date(r.safety.waitingSince).toLocaleString()}>{elapsed(r.safety.waitingSince)}</span>
                      ) : (
                        <span className="muted">—</span>
                      )}
                    </td>
                    <td data-label="Decision">
                      <div className="cell-actions">
                        <button type="button" className="btn btn-sm" onClick={() => setDeciding({ route: r, decision: 'allow' })}>
                          Allow
                        </button>
                        <button
                          type="button"
                          className="btn btn-sm btn-danger-outline"
                          onClick={() => setDeciding({ route: r, decision: 'keep' })}
                        >
                          Keep blocked
                        </button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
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
