import React from 'react';
import { Navigate, Route, Routes } from 'react-router-dom';
import { useWorkspace } from '../../contexts/WorkspaceContext';
import { useEntitlement, useWorkspaceSuspended } from '../../hooks/useEntitlement';
import LoadingSpinner from '../LoadingSpinner';
import ConversionDetail from './ConversionDetail';
import ConversionEditor from './ConversionEditor';
import ConversionList from './ConversionList';
import './Conversions.css';

const Conversions: React.FC = () => {
  const { workspaces, loading, currentWorkspaceId } = useWorkspace();
  const entitled = !useEntitlement('conversions').locked;
  const suspended = useWorkspaceSuspended();
  const workspace = workspaces.find((w) => w.id === currentWorkspaceId);

  if (!workspace) {
    return loading ? (
      <div className="container"><LoadingSpinner message="Loading workspace..." /></div>
    ) : (
      <div className="empty-state">
        <div className="empty-state-title">No workspace</div>
        <div className="empty-state-description">Conversions belong to a workspace. Create one first.</div>
      </div>
    );
  }

  // The API enforces this; here it only hides what would be refused.
  // A suspended workspace is read-only. Without the Owner's `conversions`
  // entitlement, existing conversions can still be edited, paused and
  // archived; creating and activating are what the plan locks.
  const canManage = workspace.user_role !== 'Member' && !suspended;
  const props = { workspaceId: workspace.id, canManage, entitled, suspended };
  // Keyed, so switching workspaces never shows the previous one's data.
  return (
    <Routes key={workspace.id}>
      <Route index element={<ConversionList {...props} />} />
      <Route path="new" element={canManage && entitled ? <ConversionEditor {...props} /> : <Navigate to="/conversions" replace />} />
      <Route path=":id/edit" element={canManage ? <ConversionEditor {...props} /> : <Navigate to="/conversions" replace />} />
      <Route path=":id/:tab?" element={<ConversionDetail {...props} />} />
      <Route path="*" element={<Navigate to="/conversions" replace />} />
    </Routes>
  );
};

export interface ConversionPageProps {
  workspaceId: string;
  canManage: boolean;
  /** The workspace Owner's plan includes conversions. */
  entitled?: boolean;
  /** The workspace is read-only by its Owner's plan. */
  suspended?: boolean;
}

export default Conversions;
