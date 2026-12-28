import React from 'react';
import { Link } from 'react-router-dom';
import { RefreshCw, ShieldAlert } from 'lucide-react';
import { api, count, RouteStatus, STATUS_LABELS } from '../api';
import LedgerSection from '../components/LedgerSection';
import PageHeader from '../components/PageHeader';
import Pager from '../components/Pager';
import { LoadState } from '../components/States';
import { Tone } from '../components/StatusLabel';
import { useLoad } from '../components/useLoad';
import { useRows } from '../components/usePages';

const n = (value: number) => value.toLocaleString();

const STATUSES: RouteStatus[] = ['active', 'safety', 'admin', 'plan'];

const STATUS_TONE: Record<RouteStatus, Tone> = { active: 'good', safety: 'bad', admin: 'bad', plan: 'wait' };

interface BarProps {
  to: string;
  name: string;
  /** Beside the name. */
  tag?: string;
  value: number;
  total: number;
  tone?: Tone;
}

/** One line of a list of shares. */
const Bar: React.FC<BarProps> = ({ to, name, tag, value, total, tone }) => {
  const share = total > 0 ? Math.min(100, (value / total) * 100) : 0;
  return (
    <li className="bar-row">
      <div className="bar-head">
        <span className="row">
          <Link className="ledger-name" to={to}>
            {name}
          </Link>
          {tag && <span className="tag address">{tag}</span>}
        </span>
        <span className="bar-count">{n(value)}</span>
      </div>
      <div className="bar-track" aria-hidden="true">
        <div
          className={['bar-fill', value > 0 && 'some', tone].filter(Boolean).join(' ')}
          style={{ width: `${share}%` }}
        />
      </div>
    </li>
  );
};

/** What waits for an administrator, before everything else. */
const ReviewRow: React.FC<{ waiting: number }> = ({ waiting }) =>
  waiting > 0 ? (
    <div className="review-row waits">
      <span className="review-row-text">
        <ShieldAlert size={18} aria-hidden="true" />
        {count(waiting, 'route')} waiting for review
      </span>
      <Link to="/review" className="btn btn-primary">
        Review
      </Link>
    </div>
  ) : (
    <div className="review-row">
      <span className="review-row-text">Nothing needs review.</span>
    </div>
  );

/** The state of the whole service, up to 30 seconds old. */
const Overview: React.FC = () => {
  const { data, error, loading, reload } = useLoad(api.overview, []);
  const plans = useRows(data?.users_by_plan ?? []);
  const figures = data
    ? [
        { to: '/users', label: 'Users', value: data.users },
        { to: '/users?blocked=true', label: 'Blocked users', value: data.blocked_users },
        { to: '/workspaces', label: 'Workspaces', value: data.workspaces },
        { to: '/domains', label: 'Domains', value: data.domains },
        { to: '/routes', label: 'Routes', value: data.routes.total },
      ]
    : [];

  return (
    <>
      <PageHeader title="Overview" subtitle="Service snapshot across users, workspaces, domains, and routes.">
        {data && <span className="muted small">As of {new Date(data.generated_at).toLocaleTimeString()}.</span>}
        <button type="button" className="btn" onClick={reload} disabled={loading}>
          <RefreshCw size={14} aria-hidden="true" /> Refresh
        </button>
      </PageHeader>

      <LoadState error={error} loading={loading && !data} />
      {data && (
        <>
          {data.waiting_for_review !== undefined && <ReviewRow waiting={data.waiting_for_review} />}

          <ul className="figures">
            {figures.map((f) => (
              <li key={f.label}>
                <Link className="figure" to={f.to}>
                  <span className="figure-label">{f.label}</span>
                  <span className="figure-value">{n(f.value)}</span>
                </Link>
              </li>
            ))}
          </ul>

          <div className="ledger-pair">
            <LedgerSection id="by-plan" title="Users by plan" controls={`${n(data.users)} total`}>
              <ul className="bar-list">
                {plans.rows.map((p) => (
                  <Bar
                    key={p.plan_id}
                    to={`/users?plan=${p.plan_id}`}
                    name={p.name}
                    tag={p.key}
                    value={p.users}
                    total={data.users}
                  />
                ))}
              </ul>
              <Pager label="Users by plan" {...plans.pager} />
            </LedgerSection>

            <LedgerSection id="by-status" title="Routes by status" controls={`${n(data.routes.total)} total`}>
              <ul className="bar-list">
                {STATUSES.map((s) => (
                  <Bar
                    key={s}
                    to={`/routes?status=${s}`}
                    name={STATUS_LABELS[s]}
                    value={data.routes[s]}
                    total={data.routes.total}
                    tone={STATUS_TONE[s]}
                  />
                ))}
              </ul>
              <p className="ledger-detail">
                A route with several blocks counts once: administrator first, then plan, then safety check.
              </p>
            </LedgerSection>
          </div>
        </>
      )}
    </>
  );
};

export default Overview;
