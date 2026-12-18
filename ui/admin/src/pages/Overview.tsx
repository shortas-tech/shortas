import React from 'react';
import { Link } from 'react-router-dom';
import { api, RouteStatus, STATUS_LABELS } from '../api';
import { useLoad } from '../components/useLoad';

const n = (value: number) => value.toLocaleString();

const STATUSES: RouteStatus[] = ['active', 'safety', 'admin', 'plan'];

/** The state of the whole service, up to 30 seconds old. */
const Overview: React.FC = () => {
  const { data, error, loading } = useLoad(api.overview, []);
  if (loading && !data) return <p className="muted">Loading…</p>;
  if (error) return <p className="form-error">{error}</p>;
  if (!data) return null;

  return (
    <>
      <h1>Overview</h1>
      <div className="stats">
        <Link className="stat" to="/users">
          <span className="stat-value">{n(data.users)}</span>
          <span className="stat-label">Users</span>
        </Link>
        <Link className="stat" to="/users?blocked=true">
          <span className="stat-value">{n(data.blockedUsers)}</span>
          <span className="stat-label">Blocked users</span>
        </Link>
        <div className="stat">
          <span className="stat-value">{n(data.workspaces)}</span>
          <span className="stat-label">Workspaces</span>
        </div>
        <div className="stat">
          <span className="stat-value">{n(data.domains)}</span>
          <span className="stat-label">Domains</span>
        </div>
        <Link className="stat" to="/routes">
          <span className="stat-value">{n(data.routes.total)}</span>
          <span className="stat-label">Routes</span>
        </Link>
      </div>

      <div className="columns">
        <section className="panel" aria-labelledby="by-plan">
          <h2 id="by-plan">Users by plan</h2>
          <table>
            <thead>
              <tr>
                <th>Plan</th>
                <th className="num">Users</th>
              </tr>
            </thead>
            <tbody>
              {data.usersByPlan.map((p) => (
                <tr key={p.planId}>
                  <td>
                    <Link to={`/users?plan=${p.planId}`}>{p.name}</Link> <span className="muted">{p.key}</span>
                  </td>
                  <td className="num">{n(p.users)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>

        <section className="panel" aria-labelledby="by-status">
          <h2 id="by-status">Routes by status</h2>
          <table>
            <thead>
              <tr>
                <th>Status</th>
                <th className="num">Routes</th>
              </tr>
            </thead>
            <tbody>
              {STATUSES.map((s) => (
                <tr key={s}>
                  <td>
                    <Link to={`/routes?status=${s}`}>{STATUS_LABELS[s]}</Link>
                  </td>
                  <td className="num">{n(data.routes[s])}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="muted small">
            A route with several blocks counts once: administrator first, then plan, then safety check.
          </p>
        </section>
      </div>
      <p className="muted small">As of {new Date(data.generatedAt).toLocaleTimeString()}.</p>
    </>
  );
};

export default Overview;
