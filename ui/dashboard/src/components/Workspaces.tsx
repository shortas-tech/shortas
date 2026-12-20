import React, { useState, useEffect, useCallback, useRef } from 'react';
import { Plus, Edit, Trash2, Search, Briefcase, Calendar, Shield, X, Users, UserMinus, Mail, Clock } from 'lucide-react';
import {
  apiService,
  WorkspaceDto,
  CreateWorkspaceDto,
  UserWorkspaceDto,
  UserSearchResultDto,
  InvitationDto,
  WorkspaceEntitlementsDto,
} from '../services/api';
import { useAlert } from '../contexts/AlertContext';
import { getUserInfo } from '../config/keycloak';
import Dropdown from './Dropdown';
import LoadingSpinner from './LoadingSpinner';
import './DesignSystem.css';
import { useEntitlement } from '../hooks/useEntitlement';
import { hasRoom } from '../utils/plans';
import { LockMark, SuspendedBadge, SuspendedWorkspaceHint, UpgradeHint } from './plans/PlanHints';
import { useWorkspace } from '../contexts/WorkspaceContext';

// Workspace-specific widgets with no shared DesignSystem.css equivalent —
// everything else (page header, toolbar, search box, card, badge, modal,
// form fields, empty state) uses the canonical classes directly.
const workspaceStyles = `
.ws-section-title {
  font-size: 0.75rem;
  font-weight: 600;
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.02em;
  margin: 0 0 0.75rem;
}

.ws-section-title:not(:first-child) {
  margin-top: 1.75rem;
}

.ws-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
  gap: 1rem;
  /* Stretch (not start) so every card in a row shares the tallest card's
     height - otherwise cards without a description or without edit/delete
     actions end up visibly shorter than their row neighbors. */
  align-items: stretch;
}

.ws-grid > .card {
  transition: transform var(--transition-fast), box-shadow var(--transition-normal), border-color var(--transition-fast);
  animation: fadeSlideUp 0.28s cubic-bezier(0.16, 1, 0.3, 1) both;
}

.ws-grid > .card:hover {
  transform: translateY(-2px);
  box-shadow: var(--shadow-md);
  border-color: var(--border-secondary);
}

.ws-card-top {
  display: flex;
  align-items: flex-start;
  gap: 0.875rem;
  margin-bottom: 0.75rem;
  /* Absorbs the extra height from stretching so the footer still lands at
     the same spot regardless of name/description length. */
  flex: 1;
}

.ws-icon {
  width: 40px;
  height: 40px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-lg);
  flex-shrink: 0;
  transition: transform var(--transition-fast);
}

.ws-grid > .card:hover .ws-icon {
  transform: scale(1.06);
}

.ws-icon-user {
  background: var(--color-primary-light);
  color: var(--color-primary);
}

.ws-icon-system {
  background: rgba(139, 92, 246, 0.12);
  color: #8b5cf6;
}

.ws-info {
  flex: 1;
  min-width: 0;
}

.ws-name-row {
  display: flex;
  align-items: center;
  gap: 0.4rem;
  flex-wrap: wrap;
  margin-bottom: 0.3rem;
}

.ws-name {
  font-size: 0.9375rem;
  font-weight: 600;
  color: var(--text-primary);
  margin: 0;
  line-height: 1.3;
  /* A name at or near the 255-char max has no natural break points, so
     without this it overflows the card and the whole grid instead of
     wrapping - min-width:0 lets it actually shrink inside the flex row. */
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
  max-width: 100%;
}

.ws-desc {
  font-size: 0.8125rem;
  color: var(--text-secondary);
  line-height: 1.5;
  margin: 0;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  min-height: 2.25em;
}

.ws-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  margin-top: 0.875rem;
  padding-top: 0.75rem;
  border-top: 1px solid var(--border-primary);
}

.ws-meta-group {
  display: flex;
  align-items: center;
  gap: 0.875rem;
  flex-wrap: wrap;
  min-width: 0;
}

.ws-meta {
  display: flex;
  align-items: center;
  gap: 0.3rem;
  font-size: 0.75rem;
  color: var(--text-muted);
  white-space: nowrap;
}

.ws-meta-btn {
  display: inline-flex;
  align-items: center;
  gap: 0.3rem;
  font-size: 0.75rem;
  color: var(--text-secondary);
  background: none;
  border: none;
  padding: 0.2rem 0.45rem;
  margin: -0.2rem -0.45rem;
  border-radius: var(--radius-md);
  cursor: pointer;
  white-space: nowrap;
  font-weight: 600;
  transition: background var(--transition-fast), color var(--transition-fast);
}

.ws-meta-btn:hover {
  background: var(--color-primary-light);
  color: var(--color-primary);
}

.ws-actions {
  display: flex;
  gap: 0.25rem;
  flex-shrink: 0;
  /* Reserve the same height as .ws-action-btn even when this card has no
     edit/delete buttons to show, so the footer row is identical whether
     or not a card happens to render any action buttons. */
  min-height: 30px;
}

.ws-action-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 30px;
  height: 30px;
  border: none;
  background: transparent;
  border-radius: var(--radius-md);
  color: var(--text-muted);
  cursor: pointer;
  transition: background var(--transition-fast), color var(--transition-fast), transform var(--transition-fast);
  flex-shrink: 0;
}

.ws-action-btn:hover {
  background: var(--bg-tertiary);
  color: var(--text-primary);
}

.ws-action-btn:active {
  transform: scale(0.92);
}

.ws-action-btn.danger:hover {
  background: var(--color-error-light);
  color: var(--color-error);
}

/* Members modal */
.wm-list {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  max-height: 340px;
  overflow-y: auto;
}

.wm-row {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.625rem 0.75rem;
  border-radius: var(--radius-lg);
  border: 1px solid var(--border-primary);
  background: var(--bg-primary);
  transition: background var(--transition-fast), border-color var(--transition-fast);
}

.wm-row:hover {
  background: var(--bg-tertiary);
  border-color: var(--border-secondary);
}

.wm-avatar {
  width: 34px;
  height: 34px;
  border-radius: 50%;
  background: var(--color-primary-light);
  color: var(--color-primary);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 0.75rem;
  font-weight: 700;
  flex-shrink: 0;
  text-transform: uppercase;
}

.wm-info {
  flex: 1;
  min-width: 0;
}

.wm-id {
  font-family: var(--font-family-mono);
  font-size: 0.75rem;
  color: var(--text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  display: block;
}

.wm-joined {
  font-size: 0.6875rem;
  color: var(--text-muted);
}

.wm-add-row {
  display: flex;
  gap: 0.5rem;
  align-items: flex-end;
  margin-top: 1rem;
  padding-top: 1rem;
  border-top: 1px solid var(--border-primary);
}

.wm-combobox {
  position: relative;
  flex: 1;
}

.wm-suggestions {
  position: absolute;
  top: calc(100% + 0.35rem);
  left: 0;
  right: 0;
  z-index: 20;
  background: var(--bg-elevated);
  border: 1px solid var(--border-primary);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-xl);
  max-height: 200px;
  overflow-y: auto;
  padding: 4px;
  animation: slideDownFade 0.14s cubic-bezier(0.16, 1, 0.3, 1);
}

.wm-suggestion-item {
  display: flex;
  flex-direction: column;
  width: 100%;
  text-align: left;
  padding: 0.5rem 0.75rem;
  border: none;
  border-radius: var(--radius-md);
  background: none;
  cursor: pointer;
  font-size: 0.8125rem;
  color: var(--text-primary);
  transition: background var(--transition-fast);
}

.wm-suggestion-item:hover {
  background: var(--bg-tertiary);
}

.wm-suggestion-name {
  font-size: 0.6875rem;
  color: var(--text-muted);
}

.wm-section-title {
  font-size: 0.75rem;
  font-weight: 600;
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.02em;
  margin: 1rem 0 0.5rem;
}

.wm-pending-row {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.5rem;
  border-radius: var(--radius-md);
  border: 1px dashed var(--border-primary);
}

.wm-input-error {
  border-color: var(--color-error) !important;
}

.wm-error-hint {
  display: block;
  margin-top: 0.3rem;
  font-size: 0.6875rem;
  color: var(--color-error);
}
`;

const roleLabel = (role: string) => (role === 'Member' ? 'User' : role);

// Simple format check, not RFC 5322 — good enough to catch typos before
// round-tripping to the server, which still does the authoritative validation.
const EMAIL_RE = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
const isValidEmail = (value: string) => EMAIL_RE.test(value.trim());

/* ---------- Workspace create/edit modal ---------- */
interface WorkspaceModalProps {
  show: boolean;
  workspace?: WorkspaceDto;
  onClose: () => void;
  onSave: (data: CreateWorkspaceDto) => Promise<void>;
}

const WorkspaceModal: React.FC<WorkspaceModalProps> = ({ show, workspace, onClose, onSave }) => {
  const { showToast } = useAlert();
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (show) {
      setName(workspace?.name || '');
      setDescription(workspace?.description || '');
      setSaving(false);
    }
  }, [workspace, show]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && show && !saving) onClose();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [show, saving, onClose]);

  const handleSubmit = async () => {
    const trimmedName = name.trim();
    if (!trimmedName) {
      showToast('Name is required', 'error');
      return;
    }
    if (trimmedName.length > 255) {
      showToast('Name must be 255 characters or fewer', 'error');
      return;
    }
    if (description.trim().length > 2000) {
      showToast('Description must be 2000 characters or fewer', 'error');
      return;
    }
    setSaving(true);
    try {
      await onSave({ name: name.trim(), description: description.trim() });
      onClose();
    } catch (err: any) {
      showToast(err.response?.data?.message || 'Failed to save workspace. Please try again.', 'error');
    } finally {
      setSaving(false);
    }
  };

  if (!show) return null;

  return (
    <div className="modal-overlay" onClick={() => !saving && onClose()}>
      <div className="modal" style={{ maxWidth: 460 }} onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <h3>{workspace ? 'Edit Workspace' : 'Create Workspace'}</h3>
          <button className="modal-close" onClick={() => !saving && onClose()}>
            <X size={16} />
          </button>
        </div>
        <div className="modal-body">
          <div className="form-group">
            <label className="form-label">Name</label>
            <input
              className="form-control"
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              onKeyDown={(e) => e.key === 'Enter' && !e.shiftKey && handleSubmit()}
              placeholder="Marketing, Engineering, ..."
              autoFocus
              disabled={saving}
              maxLength={255}
            />
          </div>
          <div className="form-group">
            <label className="form-label">Description (optional)</label>
            <textarea
              className="form-control"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="What is this workspace for?"
              rows={3}
              disabled={saving}
              style={{ resize: 'vertical' }}
              maxLength={2000}
            />
          </div>
        </div>
        <div className="modal-footer">
          <button className="btn btn-outline btn-sm" onClick={onClose} disabled={saving}>Cancel</button>
          <button className="btn btn-primary btn-sm" onClick={handleSubmit} disabled={saving}>
            {saving ? 'Saving...' : workspace ? 'Save Changes' : 'Create Workspace'}
          </button>
        </div>
      </div>
    </div>
  );
};

/* ---------- Members modal ---------- */
interface MembersModalProps {
  workspace: WorkspaceDto;
  canManage: boolean;
  /** Only the owner may change a member's role — admins can invite/remove but not reassign roles. */
  isOwnerViewer: boolean;
  currentUserId?: string;
  onClose: () => void;
  onMemberCountChange: (workspaceId: string, count: number) => void;
}

const INVITE_ROLE_OPTIONS = ['Admin', 'Member'];

const MembersModal: React.FC<MembersModalProps> = ({ workspace, canManage, isOwnerViewer, currentUserId, onClose, onMemberCountChange }) => {
  const { showToast, showConfirm } = useAlert();
  const [members, setMembers] = useState<UserWorkspaceDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busyUserId, setBusyUserId] = useState<string | null>(null);

  const [pendingInvitations, setPendingInvitations] = useState<InvitationDto[]>([]);
  const [busyInvitationId, setBusyInvitationId] = useState<string | null>(null);

  const [inviteEmail, setInviteEmail] = useState('');
  const [inviteRole, setInviteRole] = useState('Member');
  const [inviting, setInviting] = useState(false);
  const [suggestions, setSuggestions] = useState<UserSearchResultDto[]>([]);
  const [showSuggestions, setShowSuggestions] = useState(false);
  const comboboxRef = useRef<HTMLDivElement>(null);

  const [entitlements, setEntitlements] = useState<WorkspaceEntitlementsDto | null>(null);
  const loadEntitlements = useCallback(async () => {
    try {
      setEntitlements(await apiService.plans.forWorkspace(workspace.id));
    } catch {
      setEntitlements(null); // Display only: the API still enforces.
    }
  }, [workspace.id]);
  useEffect(() => { loadEntitlements(); }, [loadEntitlements]);

  const loadMembers = useCallback(async () => {
    try {
      setLoading(true);
      setError(null);
      const data = await apiService.workspaces.getMembers(workspace.id);
      setMembers(data);
      onMemberCountChange(workspace.id, data.length);
    } catch (err: any) {
      setError(err.response?.data?.message || 'Failed to load members');
    } finally {
      setLoading(false);
    }
  }, [workspace.id, onMemberCountChange]);

  const loadPendingInvitations = useCallback(async () => {
    if (!canManage) return;
    try {
      const data = await apiService.invitations.listPending(workspace.id);
      setPendingInvitations(data);
    } catch {
      // Non-critical - just don't show the pending list.
    }
  }, [workspace.id, canManage]);

  useEffect(() => { loadMembers(); }, [loadMembers]);
  useEffect(() => { loadPendingInvitations(); }, [loadPendingInvitations]);

  // Debounced email typeahead search.
  useEffect(() => {
    if (inviteEmail.trim().length < 2) {
      setSuggestions([]);
      return;
    }
    const handle = setTimeout(async () => {
      try {
        const results = await apiService.users.search(inviteEmail.trim());
        setSuggestions(results);
        setShowSuggestions(true);
      } catch {
        setSuggestions([]);
      }
    }, 300);
    return () => clearTimeout(handle);
  }, [inviteEmail]);

  // Close the suggestions dropdown when clicking outside it.
  useEffect(() => {
    const onClickOutside = (e: MouseEvent) => {
      if (comboboxRef.current && !comboboxRef.current.contains(e.target as Node)) {
        setShowSuggestions(false);
      }
    };
    document.addEventListener('mousedown', onClickOutside);
    return () => document.removeEventListener('mousedown', onClickOutside);
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') onClose(); };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [onClose]);

  const handleRoleChange = async (member: UserWorkspaceDto, role: string) => {
    setBusyUserId(member.userId);
    try {
      await apiService.workspaces.updateMemberRole(workspace.id, member.userId, role);
      await loadMembers();
    } catch (err: any) {
      showToast(err.response?.data?.message || 'Failed to update role', 'error');
    } finally {
      setBusyUserId(null);
    }
  };

  const handleRemove = async (member: UserWorkspaceDto) => {
    const confirmed = await showConfirm(
      `Remove this member from "${workspace.name}"?`,
      'Remove member',
      { confirmLabel: 'Remove', variant: 'danger' }
    );
    if (!confirmed) return;
    setBusyUserId(member.userId);
    try {
      await apiService.workspaces.removeMember(workspace.id, member.userId);
      await Promise.all([loadMembers(), loadEntitlements()]);
    } catch (err: any) {
      showToast(err.response?.data?.message || 'Failed to remove member', 'error');
    } finally {
      setBusyUserId(null);
    }
  };

  const handleInvite = async () => {
    const email = inviteEmail.trim();
    if (!email) return;
    if (!isValidEmail(email)) {
      showToast('Enter a valid email address', 'error');
      return;
    }
    if (email.length > 255) {
      showToast('Email must be 255 characters or fewer', 'error');
      return;
    }
    setInviting(true);
    try {
      await apiService.invitations.create(workspace.id, email, inviteRole);
      setInviteEmail('');
      setInviteRole('Member');
      setShowSuggestions(false);
      await Promise.all([loadPendingInvitations(), loadEntitlements()]);
      showToast(`Invitation sent to ${email}`, 'success');
    } catch (err: any) {
      showToast(err.response?.data?.message || 'Failed to send invitation', 'error');
    } finally {
      setInviting(false);
    }
  };

  const handleRevokeInvitation = async (invitation: InvitationDto) => {
    const confirmed = await showConfirm(
      `Revoke the pending invitation to ${invitation.invitedEmail}?`,
      'Revoke invitation',
      { confirmLabel: 'Revoke', variant: 'danger' }
    );
    if (!confirmed) return;
    setBusyInvitationId(invitation.id);
    try {
      await apiService.invitations.revoke(workspace.id, invitation.id);
      await Promise.all([loadPendingInvitations(), loadEntitlements()]);
    } catch (err: any) {
      showToast(err.response?.data?.message || 'Failed to revoke invitation', 'error');
    } finally {
      setBusyInvitationId(null);
    }
  };

  /** Restore a suspended member's access in place of an active one. */
  const handleSwap = async (member: UserWorkspaceDto, withUserId: string) => {
    setBusyUserId(member.userId);
    try {
      await apiService.plans.swapMember(workspace.id, member.userId, withUserId);
      showToast('Access restored. The member you chose is now suspended.', 'success');
      await Promise.all([loadMembers(), loadEntitlements()]);
    } catch (err: any) {
      showToast(err.response?.data?.message || 'Failed to swap members', 'error');
    } finally {
      setBusyUserId(null);
    }
  };

  const formatDate = (iso?: string) =>
    iso ? new Date(iso).toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' }) : 'Unknown';

  const suspended = entitlements?.suspended ?? !!workspace.suspendedByPlan;
  const memberRoom = !entitlements
    || hasRoom(entitlements.entitlements.values, 'workspace_members', entitlements.memberUsage.used);
  const activeMembers = members.filter((m) => m.role !== 'Owner' && !m.suspendedByPlan);

  const trimmedInviteEmail = inviteEmail.trim();
  const inviteEmailHasError = trimmedInviteEmail.length > 0 && !isValidEmail(trimmedInviteEmail);

  return (
    <div className="modal-overlay" onClick={onClose}>
      <div className="modal" style={{ maxWidth: 480 }} onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <h3>Members — {workspace.name}</h3>
          <button className="modal-close" onClick={onClose}>
            <X size={16} />
          </button>
        </div>
        <div className="modal-body">
          {loading ? (
            <LoadingSpinner message="Loading members..." />
          ) : error ? (
            <div className="alert alert-error">{error}</div>
          ) : members.length === 0 ? (
            <div className="empty-state">
              <div className="empty-state-icon"><Users size={24} /></div>
              <div className="empty-state-title">No members</div>
              <div className="empty-state-description">This workspace has no members yet.</div>
            </div>
          ) : (
            <div className="wm-list">
              {members.map((member) => {
                const isSelf = currentUserId && member.userId === currentUserId;
                const isBusy = busyUserId === member.userId;
                const displayName = member.email || member.userId;
                return (
                  <div key={member.userId} className="wm-row">
                    <div className="wm-avatar">{displayName.slice(0, 2)}</div>
                    <div className="wm-info">
                      <span className="wm-id" title={member.userId}>
                        {displayName}{isSelf ? ' (You)' : ''}
                      </span>
                      <span className="wm-joined">Joined {formatDate(member.joinedAt)}</span>
                    </div>
                    {member.suspendedByPlan && <SuspendedBadge title="No access: the Owner's plan allows fewer members." />}
                    {member.suspendedByPlan && isOwnerViewer && activeMembers.length > 0 && (
                      <select
                        className="form-control form-control-sm wm-swap"
                        aria-label={`Restore ${displayName} in place of`}
                        value=""
                        disabled={isBusy}
                        onChange={(e) => e.target.value && handleSwap(member, e.target.value)}
                      >
                        <option value="">Swap with…</option>
                        {activeMembers.map((m) => (
                          <option key={m.userId} value={m.userId}>{m.email || m.userId}</option>
                        ))}
                      </select>
                    )}
                    {member.role === 'Owner' ? (
                      <span className="badge badge-secondary">Owner</span>
                    ) : canManage ? (
                      <>
                        {isOwnerViewer ? (
                          <Dropdown
                            align="right"
                            value={member.role}
                            disabled={isBusy}
                            onChange={(v) => handleRoleChange(member, v)}
                            options={INVITE_ROLE_OPTIONS.map((r) => ({ value: r, label: roleLabel(r) }))}
                          />
                        ) : (
                          <span className="badge badge-secondary">{roleLabel(member.role)}</span>
                        )}
                        <button
                          className="ws-action-btn danger"
                          title="Remove member"
                          disabled={isBusy}
                          onClick={() => handleRemove(member)}
                        >
                          <UserMinus size={14} />
                        </button>
                      </>
                    ) : (
                      <span className="badge badge-secondary">{roleLabel(member.role)}</span>
                    )}
                  </div>
                );
              })}
            </div>
          )}

          {canManage && pendingInvitations.length > 0 && (
            <>
              <div className="wm-section-title">Pending invitations</div>
              <div className="wm-list">
                {pendingInvitations.map((invitation) => (
                  <div key={invitation.id} className="wm-pending-row">
                    <div className="wm-avatar"><Clock size={14} /></div>
                    <div className="wm-info">
                      <span className="wm-id">{invitation.invitedEmail}</span>
                      <span className="wm-joined">Invited as {roleLabel(invitation.role)}</span>
                    </div>
                    <button
                      className="ws-action-btn danger"
                      title="Revoke invitation"
                      disabled={busyInvitationId === invitation.id}
                      onClick={() => handleRevokeInvitation(invitation)}
                    >
                      <X size={14} />
                    </button>
                  </div>
                ))}
              </div>
            </>
          )}

          {canManage && suspended && <SuspendedWorkspaceHint />}
          {canManage && !suspended && !memberRoom && entitlements && (
            <UpgradeHint
              entitlement="workspace_members"
              viewerIsOwner={isOwnerViewer}
              message={`The Owner's plan allows ${entitlements.entitlements.values.workspace_members} members and invitations, and ${entitlements.memberUsage.used} are in use.`}
            />
          )}
          {canManage && !suspended && memberRoom && (
            <div className="wm-add-row">
              <div className="wm-combobox" ref={comboboxRef}>
                <label className="form-label">Invite by email</label>
                <input
                  className={`form-control ${inviteEmailHasError ? 'wm-input-error' : ''}`}
                  type="email"
                  value={inviteEmail}
                  onChange={(e) => setInviteEmail(e.target.value)}
                  onFocus={() => suggestions.length > 0 && setShowSuggestions(true)}
                  onKeyDown={(e) => e.key === 'Enter' && handleInvite()}
                  placeholder="name@company.com"
                  disabled={inviting}
                  aria-invalid={inviteEmailHasError}
                  maxLength={255}
                />
                {inviteEmailHasError && <span className="wm-error-hint">Enter a valid email address</span>}
                {showSuggestions && suggestions.length > 0 && (
                  <div className="wm-suggestions">
                    {suggestions.map((user) => (
                      <button
                        key={user.id}
                        type="button"
                        className="wm-suggestion-item"
                        onClick={() => {
                          setInviteEmail(user.email);
                          setShowSuggestions(false);
                        }}
                      >
                        <span>{user.email}</span>
                        {user.name && <span className="wm-suggestion-name">{user.name}</span>}
                      </button>
                    ))}
                  </div>
                )}
              </div>
              <Dropdown
                value={inviteRole}
                onChange={setInviteRole}
                disabled={inviting}
                options={INVITE_ROLE_OPTIONS.map((r) => ({ value: r, label: roleLabel(r) }))}
              />
              <button
                className="btn btn-primary btn-sm"
                onClick={handleInvite}
                disabled={inviting || !trimmedInviteEmail || inviteEmailHasError}
              >
                <Mail size={14} />
                Invite
              </button>
            </div>
          )}
        </div>
        <div className="modal-footer">
          <button className="btn btn-outline btn-sm" onClick={onClose}>Close</button>
        </div>
      </div>
    </div>
  );
};

/* ---------- Main component ---------- */
const Workspaces: React.FC = () => {
  const { showToast, showConfirm } = useAlert();
  const currentUserId = getUserInfo()?.sub;
  const [workspaces, setWorkspaces] = useState<WorkspaceDto[]>([]);
  const [memberCounts, setMemberCounts] = useState<Record<string, number>>({});
  const [myMemberships, setMyMemberships] = useState<Record<string, UserWorkspaceDto | undefined>>({});
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [searchTerm, setSearchTerm] = useState('');
  const [showModal, setShowModal] = useState(false);
  const [editingWorkspace, setEditingWorkspace] = useState<WorkspaceDto | undefined>();
  const [membersWorkspace, setMembersWorkspace] = useState<WorkspaceDto | undefined>();
  const workspaceLimit = useEntitlement('workspaces');
  const { refreshEntitlements } = useWorkspace();

  const loadWorkspaces = useCallback(async () => {
    // `loading` starts true and covers the first load only: reloads after
    // an edit keep the list on screen instead of flashing the page spinner.
    try {
      setError(null);
      const data = await apiService.workspaces.list();
      setWorkspaces(data);

      // The list endpoint doesn't say what role the current user holds in
      // each workspace, so derive it from the member list we fetch anyway
      // (also used for the member-count badge).
      const results = await Promise.all(
        data.map((ws) =>
          apiService.workspaces.getMembers(ws.id)
            .then((members) => ({
              id: ws.id,
              count: members.length,
              mine: members.find((m) => m.userId === currentUserId),
            }))
            .catch(() => ({ id: ws.id, count: 0, mine: undefined }))
        )
      );
      setMemberCounts(Object.fromEntries(results.map((r) => [r.id, r.count])));
      setMyMemberships(Object.fromEntries(results.map((r) => [r.id, r.mine])));
    } catch (err: any) {
      console.error('Failed to load workspaces:', err);
      setError(err.response?.data?.message || 'Failed to load workspaces');
    } finally {
      setLoading(false);
    }
  }, [currentUserId]);

  useEffect(() => { loadWorkspaces(); }, [loadWorkspaces]);

  const handleCreate = () => { setEditingWorkspace(undefined); setShowModal(true); };
  const handleEdit = (ws: WorkspaceDto) => { setEditingWorkspace(ws); setShowModal(true); };

  const handleSave = async (data: CreateWorkspaceDto) => {
    if (editingWorkspace) {
      await apiService.workspaces.update(editingWorkspace.id, data);
    } else {
      await apiService.workspaces.create(data);
    }
    await Promise.all([loadWorkspaces(), refreshEntitlements?.()]);
  };

  const handleDelete = async (ws: WorkspaceDto) => {
    const confirmed = await showConfirm(
      `Delete "${ws.name}"? This cannot be undone.`,
      'Delete workspace',
      { confirmLabel: 'Delete', variant: 'danger' }
    );
    if (!confirmed) return;
    try {
      await apiService.workspaces.delete(ws.id);
      await Promise.all([loadWorkspaces(), refreshEntitlements?.()]);
    } catch (err: any) {
      showToast(err.response?.data?.message || 'Failed to delete workspace', 'error');
    }
  };

  const handleMemberCountChange = useCallback((workspaceId: string, count: number) => {
    setMemberCounts((prev) => ({ ...prev, [workspaceId]: count }));
  }, []);

  const filtered = workspaces.filter((ws) =>
    ws.name.toLowerCase().includes(searchTerm.toLowerCase()) ||
    ws.description.toLowerCase().includes(searchTerm.toLowerCase())
  );
  const myWorkspaces = filtered.filter((ws) => ws.userRole !== 'Admin' && ws.userRole !== 'Member');
  const sharedWorkspaces = filtered.filter((ws) => ws.userRole === 'Admin' || ws.userRole === 'Member');

  const formatDate = (iso?: string) =>
    iso ? new Date(iso).toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' }) : 'Unknown';

  // Owned, non-personal workspaces the plan keeps active: what a suspended one can swap with.
  const activeOwned = workspaces.filter((ws) => !ws.isSystem && ws.userRole === 'Owner' && !ws.suspendedByPlan);

  const handleSwap = async (ws: WorkspaceDto, withId: string) => {
    try {
      await apiService.plans.swapWorkspace(ws.id, withId);
      showToast(`"${ws.name}" is active again. The workspace you chose is now read-only.`, 'success');
      await Promise.all([loadWorkspaces(), refreshEntitlements?.()]);
    } catch (err: any) {
      showToast(err.response?.data?.message || 'Failed to swap workspaces', 'error');
    }
  };

  const createButton = (
    <button
      className="btn btn-primary btn-sm"
      onClick={handleCreate}
      disabled={workspaceLimit.locked}
      title={workspaceLimit.locked ? 'Your plan allows no more workspaces' : undefined}
    >
      <Plus size={16} />
      Create Workspace
      {workspaceLimit.locked && <LockMark entitlement="workspaces" />}
    </button>
  );

  const renderCard = (ws: WorkspaceDto) => {
    const isSystem = ws.isSystem;
    const myMembership = myMemberships[ws.id];
    const canEdit = !isSystem && !ws.suspendedByPlan && (myMembership?.isOwner || myMembership?.isAdmin);
    const canDelete = !isSystem && myMembership?.isOwner;
    const memberCount = memberCounts[ws.id];

    return (
      <div key={ws.id} className="card" style={{ padding: '1.25rem', display: 'flex', flexDirection: 'column', height: '100%' }}>
        <div className="ws-card-top">
          <div className={`ws-icon ${isSystem ? 'ws-icon-system' : 'ws-icon-user'}`}>
            {isSystem ? <Shield size={18} /> : <Briefcase size={18} />}
          </div>
          <div className="ws-info">
            <div className="ws-name-row">
              <h3 className="ws-name">{ws.name}</h3>
              {isSystem && <span className="badge badge-primary">System</span>}
              {myMembership?.role && <span className="badge badge-secondary">{roleLabel(myMembership.role)}</span>}
              {ws.suspendedByPlan && <SuspendedBadge title="Read-only: the Owner's plan allows fewer workspaces." />}
              {ws.membershipSuspended && <SuspendedBadge title="Your membership is suspended: the Owner's plan allows fewer members." />}
            </div>
            <p className="ws-desc">{ws.description || 'No description.'}</p>
          </div>
        </div>

        <div className="ws-footer">
          <div className="ws-meta-group">
            <span className="ws-meta">
              <Calendar size={12} />
              {formatDate(ws.createdAt)}
            </span>
            <button className="ws-meta-btn" onClick={() => setMembersWorkspace(ws)}>
              <Users size={12} />
              {memberCount ?? '—'} member{memberCount === 1 ? '' : 's'}
            </button>
          </div>
          <div className="ws-actions">
            {ws.suspendedByPlan && ws.userRole === 'Owner' && activeOwned.length > 0 && (
              <select
                className="form-control form-control-sm"
                aria-label={`Make ${ws.name} active in place of`}
                value=""
                onChange={(e) => e.target.value && handleSwap(ws, e.target.value)}
              >
                <option value="">Swap with…</option>
                {activeOwned.map((o) => <option key={o.id} value={o.id}>{o.name}</option>)}
              </select>
            )}
            {canEdit && (
              <button className="ws-action-btn" onClick={() => handleEdit(ws)} title="Edit">
                <Edit size={14} />
              </button>
            )}
            {canDelete && (
              <button className="ws-action-btn danger" onClick={() => handleDelete(ws)} title="Delete">
                <Trash2 size={14} />
              </button>
            )}
          </div>
        </div>
      </div>
    );
  };

  if (loading) return <div className="container"><LoadingSpinner message="Loading workspaces..." /></div>;

  return (
    <>
      <style>{workspaceStyles}</style>
      <div className="container">
        <div className="page-header">
          <div className="page-title-section">
            <h1 className="page-title">Workspaces</h1>
            <p className="page-subtitle">Organize your routes and collaborate with your team</p>
          </div>
          <div className="page-actions">{createButton}</div>
        </div>

        {workspaceLimit.locked && (
          <UpgradeHint
            entitlement="workspaces"
            message={`Your plan allows ${workspaceLimit.value ?? 0} workspace${workspaceLimit.value === 1 ? '' : 's'} besides your personal one, and ${workspaceLimit.used ?? 0} are in use.`}
          />
        )}

        <div className="toolbar">
          <div className="toolbar-section">
            <div className="search-box" style={{ flex: 1, maxWidth: 360, marginBottom: 0 }}>
              <Search size={15} />
              <input
                type="text"
                placeholder="Search workspaces..."
                value={searchTerm}
                onChange={(e) => setSearchTerm(e.target.value)}
              />
            </div>
            <span className="text-sm text-muted" style={{ whiteSpace: 'nowrap' }}>
              {filtered.length} workspace{filtered.length !== 1 ? 's' : ''}
            </span>
          </div>
        </div>

        {error && (
          <div className="alert alert-error" style={{ marginBottom: '1rem' }}>{error}</div>
        )}

        {/* Cards */}
        {filtered.length === 0 ? (
          <div className="ws-grid">
            <div className="empty-state" style={{ gridColumn: '1 / -1' }}>
              <div className="empty-state-icon">
                <Briefcase size={24} />
              </div>
              <div className="empty-state-title">{searchTerm ? 'No matches' : 'No workspaces yet'}</div>
              <div className="empty-state-description" style={{ maxWidth: 320, margin: '0 auto 1.25rem' }}>
                {searchTerm
                  ? 'Try a different search term.'
                  : 'Create a workspace to organize your routes and collaborate with your team.'}
              </div>
              {!searchTerm && createButton}
            </div>
          </div>
        ) : (
          <>
            {myWorkspaces.length > 0 && (
              <>
                <h2 className="ws-section-title">My Workspaces</h2>
                <div className="ws-grid">{myWorkspaces.map(renderCard)}</div>
              </>
            )}
            {sharedWorkspaces.length > 0 && (
              <>
                <h2 className="ws-section-title">Shared with Me</h2>
                <div className="ws-grid">{sharedWorkspaces.map(renderCard)}</div>
              </>
            )}
          </>
        )}
      </div>

      <WorkspaceModal
        show={showModal}
        workspace={editingWorkspace}
        onClose={() => { setShowModal(false); setEditingWorkspace(undefined); }}
        onSave={handleSave}
      />

      {membersWorkspace && (
        <MembersModal
          workspace={membersWorkspace}
          canManage={!!(myMemberships[membersWorkspace.id]?.isOwner || myMemberships[membersWorkspace.id]?.isAdmin)}
          isOwnerViewer={!!myMemberships[membersWorkspace.id]?.isOwner}
          currentUserId={currentUserId}
          onClose={() => setMembersWorkspace(undefined)}
          onMemberCountChange={handleMemberCountChange}
        />
      )}
    </>
  );
};

export default Workspaces;
