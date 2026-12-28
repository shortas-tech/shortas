import React from 'react';
import { Link, useParams } from 'react-router-dom';
import { api, count } from '../api';
import LedgerSection from '../components/LedgerSection';
import LedgerTable, { Cell, None, Row } from '../components/LedgerTable';
import OwnerLink from '../components/OwnerLink';
import PageHeader from '../components/PageHeader';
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
    <LedgerSection id="members-title" title="Members">
      {!items && <LoadState error={error} loading={loading} />}
      {items && items.length === 0 && <p className="ledger-empty">None.</p>}
      {items && items.length > 0 && (
        <LedgerTable columns={[{ name: 'Member' }, { name: 'Role' }, { name: 'Joined' }, { name: 'Plan' }]}>
          {items.map((m) => (
            <Row key={m.user_id}>
              <Cell>
                {m.email ? (
                  <Link className="ledger-name" to={`/users/${encodeURIComponent(m.user_id)}`}>
                    {m.email}
                  </Link>
                ) : (
                  <span className="muted">{m.user_id} (no longer a user)</span>
                )}
              </Cell>
              <Cell label="Role">{m.role}</Cell>
              <Cell label="Joined" className="nowrap muted">{new Date(m.joined_at).toLocaleDateString()}</Cell>
              <Cell label="Plan" wide={m.plan_suspended}>{m.plan_suspended ? <PlanSuspended /> : <None />}</Cell>
            </Row>
          ))}
        </LedgerTable>
      )}
      <Pager label="Members" {...pager} />
    </LedgerSection>
  );
};

const Invitations: React.FC<{ workspaceId: string }> = ({ workspaceId }) => {
  const { items, error, loading, pager } = usePages(
    (cursor) => api.invitations(workspaceId, { limit: LIMIT, cursor }),
    workspaceId
  );
  return (
    <LedgerSection id="invitations-title" title="Pending invitations">
      {!items && <LoadState error={error} loading={loading} />}
      {items && items.length === 0 && <p className="ledger-empty">None.</p>}
      {items && items.length > 0 && (
        <LedgerTable columns={[{ name: 'Invited' }, { name: 'Role' }, { name: 'Sent by' }, { name: 'Expires' }]}>
          {items.map((i) => (
            <Row key={i.id}>
              <Cell className="strong">{i.email}</Cell>
              <Cell label="Role">{i.role}</Cell>
              <Cell label="Sent by" wide>{i.invited_by_email ?? i.invited_by}</Cell>
              <Cell label="Expires" wide className="muted">{new Date(i.expires_at).toLocaleString()}</Cell>
            </Row>
          ))}
        </LedgerTable>
      )}
      <Pager label="Pending invitations" {...pager} />
    </LedgerSection>
  );
};

/** One workspace with its members and pending invitations. */
const WorkspaceDetail: React.FC = () => {
  const { workspaceId = '' } = useParams();
  const { data: w, error, loading } = useLoad(() => api.workspace(workspaceId), [workspaceId]);
  if (!w) return <LoadState error={error} loading={loading} />;

  return (
    <>
      <PageHeader
        title={w.name}
        back={{ to: '/workspaces', label: 'Workspaces' }}
        labels={
          <>
            <span className="tag">{w.type}</span>
            {w.plan_suspended && <PlanSuspended />}
          </>
        }
        facts={[
          `Created ${new Date(w.created_at).toLocaleDateString()}`,
          count(w.members, 'member'),
          <Link to={`/routes?workspace=${w.id}`}>{count(w.routes, 'route')}</Link>,
          <OwnerLink of={w} none="No owner" />,
        ]}
      />
      <Members workspaceId={w.id} />
      <Invitations workspaceId={w.id} />
    </>
  );
};

export default WorkspaceDetail;
