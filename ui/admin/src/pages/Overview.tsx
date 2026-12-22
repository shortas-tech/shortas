import React from 'react';
import { Link } from 'react-router-dom';
import {
  AlertCircle,
  ArrowUpRight,
  CreditCard,
  Globe,
  Layers,
  Link2,
  RefreshCw,
  Shield,
  ShieldAlert,
  UserX,
  Users,
} from 'lucide-react';
import { api, RouteStatus, STATUS_LABELS } from '../api';
import Pager from '../components/Pager';
import { useLoad } from '../components/useLoad';
import { useRows } from '../components/usePages';

const n = (value: number) => value.toLocaleString();

const STATUSES: RouteStatus[] = ['active', 'safety', 'admin', 'plan'];

const STATUS_BAR_CLASS: Record<RouteStatus, string> = {
  active: 'bar-fill bar-fill-ok',
  safety: 'bar-fill bar-fill-danger',
  admin: 'bar-fill bar-fill-danger',
  plan: 'bar-fill bar-fill-warn',
};

const STATUS_DOT_COLOR: Record<RouteStatus, string> = {
  active: 'var(--ok-dot)',
  safety: 'var(--danger-dot)',
  admin: 'var(--danger-dot)',
  plan: 'var(--warn-dot)',
};

const pct = (part: number, total: number) => (total > 0 ? Math.min(100, Math.round((part / total) * 100)) : 0);

/** The state of the whole service, up to 30 seconds old. */
const Overview: React.FC = () => {
  const { data, error, loading, reload } = useLoad(api.overview, []);
  const plans = useRows(data?.usersByPlan ?? []);

  if (loading && !data) {
    return (
      <div className="loading-state">
        <span className="spinner" aria-hidden="true" />
        <span>Loading…</span>
      </div>
    );
  }
  if (error) {
    return (
      <div className="alert alert-error" role="alert">
        <AlertCircle size={16} aria-hidden="true" />
        <span>{error}</span>
      </div>
    );
  }
  if (!data) return null;

  return (
    <>
      <div className="page-header">
        <div className="page-header-main">
          <h1>Overview</h1>
          <p className="page-subtitle">Service snapshot across users, workspaces, domains, and routes.</p>
        </div>
        <div className="page-header-meta">
          <span className="muted small">As of {new Date(data.generatedAt).toLocaleTimeString()}.</span>
          <button type="button" className="btn btn-sm" onClick={reload} disabled={loading}>
            <RefreshCw size={14} aria-hidden="true" /> Refresh
          </button>
        </div>
      </div>

      <div className="stats">
        <Link className="stat" to="/users">
          <div className="stat-top">
            <span className="stat-icon stat-icon-accent" aria-hidden="true">
              <Users size={16} />
            </span>
            <ArrowUpRight size={15} className="stat-arrow" aria-hidden="true" />
          </div>
          <div className="stat-body">
            <span className="stat-value">{n(data.users)}</span>
            <span className="stat-label">Users</span>
          </div>
        </Link>

        {data.waitingForReview !== undefined && (
          <Link className={data.waitingForReview > 0 ? 'stat stat-danger' : 'stat'} to="/review">
            <div className="stat-top">
              <span
                className={data.waitingForReview > 0 ? 'stat-icon stat-icon-danger' : 'stat-icon'}
                aria-hidden="true"
              >
                <ShieldAlert size={16} />
              </span>
              <ArrowUpRight size={15} className="stat-arrow" aria-hidden="true" />
            </div>
            <div className="stat-body">
              <span className="stat-value">{n(data.waitingForReview)}</span>
              <span className="stat-label">Waiting for review</span>
            </div>
          </Link>
        )}

        <Link className={data.blockedUsers > 0 ? 'stat stat-danger' : 'stat'} to="/users?blocked=true">
          <div className="stat-top">
            <span
              className={data.blockedUsers > 0 ? 'stat-icon stat-icon-danger' : 'stat-icon'}
              aria-hidden="true"
            >
              <UserX size={16} />
            </span>
            <ArrowUpRight size={15} className="stat-arrow" aria-hidden="true" />
          </div>
          <div className="stat-body">
            <span className="stat-value">{n(data.blockedUsers)}</span>
            <span className="stat-label">Blocked users</span>
          </div>
        </Link>

        <Link className="stat" to="/workspaces">
          <div className="stat-top">
            <span className="stat-icon" aria-hidden="true">
              <Layers size={16} />
            </span>
            <ArrowUpRight size={15} className="stat-arrow" aria-hidden="true" />
          </div>
          <div className="stat-body">
            <span className="stat-value">{n(data.workspaces)}</span>
            <span className="stat-label">Workspaces</span>
          </div>
        </Link>

        <Link className="stat" to="/domains">
          <div className="stat-top">
            <span className="stat-icon" aria-hidden="true">
              <Globe size={16} />
            </span>
            <ArrowUpRight size={15} className="stat-arrow" aria-hidden="true" />
          </div>
          <div className="stat-body">
            <span className="stat-value">{n(data.domains)}</span>
            <span className="stat-label">Domains</span>
          </div>
        </Link>

        <Link className="stat" to="/routes">
          <div className="stat-top">
            <span className="stat-icon stat-icon-accent" aria-hidden="true">
              <Link2 size={16} />
            </span>
            <ArrowUpRight size={15} className="stat-arrow" aria-hidden="true" />
          </div>
          <div className="stat-body">
            <span className="stat-value">{n(data.routes.total)}</span>
            <span className="stat-label">Routes</span>
          </div>
        </Link>
      </div>

      <div className="columns">
        <section className="panel" aria-labelledby="by-plan">
          <div className="panel-header">
            <div className="panel-header-title">
              <CreditCard size={16} className="panel-header-icon" aria-hidden="true" />
              <h2 id="by-plan">Users by plan</h2>
            </div>
            <span className="muted small">{n(data.users)} total</span>
          </div>
          <div className="table-scroll">
            <table>
              <thead>
                <tr>
                  <th>Plan</th>
                  <th className="num">Users</th>
                </tr>
              </thead>
              <tbody>
                {plans.rows.map((p) => {
                  const share = pct(p.users, data.users);
                  return (
                    <tr key={p.planId}>
                      <td>
                        <div className="metric-bar-cell">
                          <div className="metric-bar-head">
                            <Link className="cell-primary" to={`/users?plan=${p.planId}`}>
                              {p.name}
                            </Link>
                            <span className="badge badge-neutral">{p.key}</span>
                          </div>
                          <div className="bar-track" aria-hidden="true">
                            <div className="bar-fill" style={{ width: `${share}%` }} />
                          </div>
                        </div>
                      </td>
                      <td className="num cell-primary">{n(p.users)}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          <Pager label="Users by plan" {...plans.pager} />
        </section>

        <section className="panel" aria-labelledby="by-status">
          <div className="panel-header">
            <div className="panel-header-title">
              <Shield size={16} className="panel-header-icon" aria-hidden="true" />
              <h2 id="by-status">Routes by status</h2>
            </div>
            <span className="muted small">{n(data.routes.total)} total</span>
          </div>
          <div className="table-scroll">
            <table>
              <thead>
                <tr>
                  <th>Status</th>
                  <th className="num">Routes</th>
                </tr>
              </thead>
              <tbody>
                {STATUSES.map((s) => {
                  const count = data.routes[s];
                  const share = pct(count, data.routes.total);
                  return (
                    <tr key={s}>
                      <td>
                        <div className="metric-bar-cell">
                          <div className="metric-bar-head">
                            <span
                              className="badge-dot"
                              style={{ background: STATUS_DOT_COLOR[s] }}
                              aria-hidden="true"
                            />
                            <Link className="cell-primary" to={`/routes?status=${s}`}>
                              {STATUS_LABELS[s]}
                            </Link>
                          </div>
                          <div className="bar-track" aria-hidden="true">
                            <div className={STATUS_BAR_CLASS[s]} style={{ width: `${share}%` }} />
                          </div>
                        </div>
                      </td>
                      <td className="num cell-primary">{n(count)}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          <div className="panel-footer">
            <p className="muted small">
              A route with several blocks counts once: administrator first, then plan, then safety check.
            </p>
          </div>
        </section>
      </div>
    </>
  );
};

export default Overview;
