import React from 'react';
import { Link, useParams } from 'react-router-dom';
import { ArrowLeft, Mail, Users } from 'lucide-react';
import { api, count } from '../api';
import OwnerLink from '../components/OwnerLink';
import Pager from '../components/Pager';
import { LoadState, PlanSuspended } from '../components/States';
import { useLoad } from '../components/useLoad';
import { usePages } from '../components/usePages';

const LIMIT = 20;

const Members: React.FC<{ workspaceId: string }> = ({ workspaceId }) => {
  const { items, error, loading, pager } = usePages(
    (cursor) => api.members(workspaceId, { limit: LIMIT, cursor }),
    workspaceId
  );
  return (
    <section className="panel" aria-labelledby="members-title">
      <div className="panel-header">
        <div className="panel-header-title">
          <Users size={16} className="panel-header-icon" aria-hidden="true" />
          <h2 id="members-title">Members</h2>
        </div>
      </div>
      {!items || items.length === 0 ? (
        <div className="panel-body">
          <LoadState error={error} loading={loading} />
          {items && <p className="muted small">None.</p>}
        </div>
      ) : (
        <>
          <div className="table-scroll">
            <table className="table-cards">
              <thead>
                <tr>
                  <th>Member</th>
                  <th>Role</th>
                  <th>Joined</th>
                  <th>Plan</th>
                </tr>
              </thead>
              <tbody>
                {items.map((m) => (
                  <tr key={m.userId}>
                    <td className="cell-break">
                      {m.email ? (
                        <Link className="cell-primary" to={`/users/${encodeURIComponent(m.userId)}`}>
                          {m.email}
                        </Link>
                      ) : (
                        <span className="muted">{m.userId} (no longer a user)</span>
                      )}
                    </td>
                    <td data-label="Role">
                      <span className="badge badge-neutral">{m.role}</span>
                    </td>
                    <td data-label="Joined" className="nowrap muted small">{new Date(m.joinedAt).toLocaleDateString()}</td>
                    <td data-label="Plan">{m.planSuspended ? <PlanSuspended /> : <span className="muted">—</span>}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <Pager label="Members" {...pager} />
        </>
      )}
    </section>
  );
};

const Invitations: React.FC<{ workspaceId: string }> = ({ workspaceId }) => {
  const { items, error, loading, pager } = usePages(
    (cursor) => api.invitations(workspaceId, { limit: LIMIT, cursor }),
    workspaceId
  );
  return (
    <section className="panel" aria-labelledby="invitations-title">
      <div className="panel-header">
        <div className="panel-header-title">
          <Mail size={16} className="panel-header-icon" aria-hidden="true" />
          <h2 id="invitations-title">Pending invitations</h2>
        </div>
      </div>
      {!items || items.length === 0 ? (
        <div className="panel-body">
          <LoadState error={error} loading={loading} />
          {items && <p className="muted small">None.</p>}
        </div>
      ) : (
        <>
          <div className="table-scroll">
            <table className="table-cards">
              <thead>
                <tr>
                  <th>Invited</th>
                  <th>Role</th>
                  <th>Sent by</th>
                  <th>Expires</th>
                </tr>
              </thead>
              <tbody>
                {items.map((i) => (
                  <tr key={i.id}>
                    <td className="cell-break cell-primary">{i.email}</td>
                    <td data-label="Role">
                      <span className="badge badge-neutral">{i.role}</span>
                    </td>
                    <td data-label="Sent by" className="cell-break">
                      {i.invitedByEmail ?? i.invitedBy}
                    </td>
                    <td data-label="Expires" className="nowrap muted small">{new Date(i.expiresAt).toLocaleString()}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <Pager label="Pending invitations" {...pager} />
        </>
      )}
    </section>
  );
};

/** One workspace with its members and pending invitations. */
const WorkspaceDetail: React.FC = () => {
  const { workspaceId = '' } = useParams();
  const { data: w, error, loading } = useLoad(() => api.workspace(workspaceId), [workspaceId]);
  if (!w) return <LoadState error={error} loading={loading} />;

  return (
    <>
      <div>
        <Link to="/workspaces" className="back-link">
          <ArrowLeft size={14} aria-hidden="true" /> Workspaces
        </Link>
        <div className="detail-hero">
          <div className="page-header-main">
            <div className="detail-title-row">
              <h1>{w.name}</h1>
              <span className="badge badge-neutral">{w.type}</span>
              {w.planSuspended && <PlanSuspended />}
            </div>
            <div className="meta-strip">
              <span>Created {new Date(w.createdAt).toLocaleDateString()}</span>
              <span className="meta-dot">·</span>
              <span>{count(w.members, 'member')}</span>
              <span className="meta-dot">·</span>
              <Link to={`/routes?workspace=${w.id}`}>{count(w.routes, 'route')}</Link>
              <span className="meta-dot">·</span>
              <OwnerLink of={w} none="No owner" />
            </div>
          </div>
        </div>
      </div>
      <Members workspaceId={w.id} />
      <Invitations workspaceId={w.id} />
    </>
  );
};

export default WorkspaceDetail;
