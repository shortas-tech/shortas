import React, { useState, useEffect, useCallback, useRef } from 'react';
import { Edit, Mail, Plus, Search, Trash2, UserMinus, Users, X } from 'lucide-react';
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
import { getUserInfo } from '../config/auth';
import Dropdown from './Dropdown';
import LoadingSpinner from './LoadingSpinner';
import ActionsMenu from './ActionsMenu';
import Dialog from './Dialog';
import LedgerSection, { LoadError } from './LedgerSection';
import './DesignSystem.css';
import './Workspaces.css';
import { useEntitlement } from '../hooks/useEntitlement';
import { hasRoom } from '../utils/plans';
import { LockMark, SuspendedBadge, SuspendedWorkspaceHint, UpgradeHint } from './plans/PlanHints';
import { useWorkspace } from '../contexts/WorkspaceContext';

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
    <Dialog
      title={workspace ? 'Edit Workspace' : 'Create Workspace'}
      width={460}
      busy={saving}
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn btn-outline" onClick={onClose} disabled={saving}>Cancel</button>
          <button type="button" className="btn btn-primary" onClick={handleSubmit} disabled={saving}>
            {saving ? 'Saving...' : workspace ? 'Save Changes' : 'Create Workspace'}
          </button>
        </>
      }
    >
      <div className="dialog-fields">
        <div className="field">
          <label className="field-label" htmlFor="workspace-name">Name</label>
          <input
            id="workspace-name"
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
        <div className="field">
          <label className="field-label" htmlFor="workspace-description">Description (optional)</label>
          <textarea
            id="workspace-description"
            className="form-control"
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            placeholder="What is this workspace for?"
            rows={3}
            disabled={saving}
            maxLength={2000}
          />
        </div>
      </div>
    </Dialog>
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

  const handleRoleChange = async (member: UserWorkspaceDto, role: string) => {
    setBusyUserId(member.user_id);
    try {
      await apiService.workspaces.updateMemberRole(workspace.id, member.user_id, role);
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
    setBusyUserId(member.user_id);
    try {
      await apiService.workspaces.removeMember(workspace.id, member.user_id);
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
      `Revoke the pending invitation to ${invitation.invited_email}?`,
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
    setBusyUserId(member.user_id);
    try {
      await apiService.plans.swapMember(workspace.id, member.user_id, withUserId);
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

  const suspended = entitlements?.suspended ?? !!workspace.suspended_by_plan;
  const memberRoom = !entitlements
    || hasRoom(entitlements.entitlements.values, 'workspace_members', entitlements.member_usage.used);
  const activeMembers = members.filter((m) => m.role !== 'Owner' && !m.suspended_by_plan);

  const trimmedInviteEmail = inviteEmail.trim();
  const inviteEmailHasError = trimmedInviteEmail.length > 0 && !isValidEmail(trimmedInviteEmail);

  return (
    <Dialog
      title={`Members — ${workspace.name}`}
      width={560}
      onClose={onClose}
      footer={<button type="button" className="btn btn-outline" onClick={onClose}>Close</button>}
    >
      {loading ? (
        <LoadingSpinner message="Loading members..." />
      ) : error ? (
        <div className="alert alert-error" role="alert">{error}</div>
      ) : members.length === 0 ? (
        <p className="field-hint">This workspace has no members yet.</p>
      ) : (
        <ul className="ledger-rows">
          {members.map((member) => {
            const isSelf = currentUserId && member.user_id === currentUserId;
            const isBusy = busyUserId === member.user_id;
            const displayName = member.email || member.user_id;
            const canChange = canManage && member.role !== 'Owner';
            return (
              <li key={member.user_id} className="wm-row">
                <div className="wm-info">
                  <div className="ledger-name" title={displayName}>
                    {displayName}{isSelf ? ' (You)' : ''}
                  </div>
                  <div className="ledger-detail">Joined {formatDate(member.joined_at)}</div>
                </div>
                <div className="wm-actions">
                  {member.suspended_by_plan && <SuspendedBadge title="No access: the Owner's plan allows fewer members." />}
                  {member.suspended_by_plan && isOwnerViewer && activeMembers.length > 0 && (
                    <select
                      className="form-control form-control-sm"
                      aria-label={`Restore ${displayName} in place of`}
                      value=""
                      disabled={isBusy}
                      onChange={(e) => e.target.value && handleSwap(member, e.target.value)}
                    >
                      <option value="">Swap with…</option>
                      {activeMembers.map((m) => (
                        <option key={m.user_id} value={m.user_id}>{m.email || m.user_id}</option>
                      ))}
                    </select>
                  )}
                  {canChange && isOwnerViewer ? (
                    <Dropdown
                      align="right"
                      label={`Role of ${displayName}`}
                      value={member.role}
                      disabled={isBusy}
                      onChange={(v) => handleRoleChange(member, v)}
                      options={INVITE_ROLE_OPTIONS.map((r) => ({ value: r, label: roleLabel(r) }))}
                    />
                  ) : (
                    <span className="status-label">{roleLabel(member.role)}</span>
                  )}
                  {canChange && (
                    <button
                      type="button"
                      className="row-btn"
                      title="Remove member"
                      aria-label={`Remove member ${displayName}`}
                      disabled={isBusy}
                      onClick={() => handleRemove(member)}
                    >
                      <UserMinus size={14} aria-hidden="true" />
                    </button>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}

      {canManage && pendingInvitations.length > 0 && (
        <>
          <h4 className="field-label wm-section-title">Pending invitations</h4>
          <ul className="ledger-rows">
            {pendingInvitations.map((invitation) => (
              <li key={invitation.id} className="wm-row">
                <div className="wm-info">
                  <div className="ledger-name" title={invitation.invited_email}>{invitation.invited_email}</div>
                  <div className="ledger-detail">Invited as {roleLabel(invitation.role)}</div>
                </div>
                <button
                  type="button"
                  className="row-btn"
                  title="Revoke invitation"
                  aria-label={`Revoke invitation to ${invitation.invited_email}`}
                  disabled={busyInvitationId === invitation.id}
                  onClick={() => handleRevokeInvitation(invitation)}
                >
                  <X size={14} aria-hidden="true" />
                </button>
              </li>
            ))}
          </ul>
        </>
      )}

      {canManage && suspended && <SuspendedWorkspaceHint />}
      {canManage && !suspended && !memberRoom && entitlements && (
        <UpgradeHint
          entitlement="workspace_members"
          viewerIsOwner={isOwnerViewer}
          message={`The Owner's plan allows ${entitlements.entitlements.values.workspace_members} members and invitations, and ${entitlements.member_usage.used} are in use.`}
        />
      )}
      {canManage && !suspended && memberRoom && (
        <div ref={comboboxRef}>
          <div className="wm-add-row">
            <div className="field wm-combobox">
              <label className="field-label" htmlFor="invite-email">Invite by email</label>
              <input
                id="invite-email"
                className={`form-control${inviteEmailHasError ? ' invalid' : ''}`}
                type="email"
                value={inviteEmail}
                onChange={(e) => setInviteEmail(e.target.value)}
                onFocus={() => suggestions.length > 0 && setShowSuggestions(true)}
                onKeyDown={(e) => e.key === 'Enter' && handleInvite()}
                placeholder="name@company.com"
                disabled={inviting}
                aria-invalid={inviteEmailHasError}
                aria-describedby="invite-email-error"
                maxLength={255}
              />
            </div>
            <Dropdown
              label="Role"
              value={inviteRole}
              onChange={setInviteRole}
              disabled={inviting}
              options={INVITE_ROLE_OPTIONS.map((r) => ({ value: r, label: roleLabel(r) }))}
            />
            <button
              type="button"
              className="btn btn-primary"
              onClick={handleInvite}
              disabled={inviting || !trimmedInviteEmail || inviteEmailHasError}
            >
              <Mail size={14} aria-hidden="true" />
              Invite
            </button>
          </div>
          {inviteEmailHasError && <p id="invite-email-error" className="field-error">Enter a valid email address</p>}
          {/* In the dialog's flow: a floating list would be cut off by it. */}
          {showSuggestions && suggestions.length > 0 && (
            <div className="wm-suggestions">
              {suggestions.map((user) => (
                <button
                  key={user.id}
                  type="button"
                  className="action-menu-item"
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
      )}
    </Dialog>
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
              mine: members.find((m) => m.user_id === currentUserId),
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
  const myWorkspaces = filtered.filter((ws) => ws.user_role !== 'Admin' && ws.user_role !== 'Member');
  const sharedWorkspaces = filtered.filter((ws) => ws.user_role === 'Admin' || ws.user_role === 'Member');

  const formatDate = (iso?: string) =>
    iso ? new Date(iso).toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' }) : 'Unknown';

  // Owned, non-personal workspaces the plan keeps active: what a suspended one can swap with.
  const activeOwned = workspaces.filter((ws) => !ws.is_system && ws.user_role === 'Owner' && !ws.suspended_by_plan);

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
      type="button"
      className="btn btn-primary"
      onClick={handleCreate}
      disabled={workspaceLimit.locked}
      title={workspaceLimit.locked ? 'Your plan allows no more workspaces' : undefined}
    >
      <Plus size={16} />
      Create Workspace
      {workspaceLimit.locked && <LockMark entitlement="workspaces" />}
    </button>
  );

  const renderRow = (ws: WorkspaceDto) => {
    const isSystem = ws.is_system;
    const myMembership = myMemberships[ws.id];
    const canEdit = !isSystem && !ws.suspended_by_plan && (myMembership?.is_owner || myMembership?.is_admin);
    const canDelete = !isSystem && myMembership?.is_owner;
    const memberCount = memberCounts[ws.id];

    return (
      <li key={ws.id} className="ledger-row wraps">
        <div className="ledger-row-main">
          <div className="ledger-row-head">
            <h4 className="ledger-name" title={ws.name}>{ws.name}</h4>
            {isSystem && <span className="status-label info">System</span>}
            {myMembership?.role && <span className="status-label">{roleLabel(myMembership.role)}</span>}
            {ws.suspended_by_plan && <SuspendedBadge title="Read-only: the Owner's plan allows fewer workspaces." />}
            {ws.membership_suspended && <SuspendedBadge title="Your membership is suspended: the Owner's plan allows fewer members." />}
          </div>
          <div className="ledger-detail">{ws.description || 'No description.'}</div>
          <div className="ledger-detail">Created {formatDate(ws.created_at)}</div>
        </div>
        <div className="ledger-row-actions">
          {ws.suspended_by_plan && ws.user_role === 'Owner' && activeOwned.length > 0 && (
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
          <button type="button" className="btn btn-outline btn-sm" onClick={() => setMembersWorkspace(ws)}>
            <Users size={14} aria-hidden="true" />
            {memberCount ?? '—'} member{memberCount === 1 ? '' : 's'}
          </button>
          {canEdit && (
            <button type="button" className="btn btn-outline btn-sm" onClick={() => handleEdit(ws)}>
              <Edit size={14} aria-hidden="true" />
              Edit
            </button>
          )}
          {canDelete && (
            <ActionsMenu
              name={ws.name}
              groups={[{
                actions: [{
                  key: 'delete',
                  label: 'Delete workspace',
                  icon: <Trash2 size={14} />,
                  danger: true,
                  onSelect: () => handleDelete(ws),
                }],
              }]}
            />
          )}
        </div>
      </li>
    );
  };

  const count = (n: number) => `${n} workspace${n !== 1 ? 's' : ''}`;

  if (loading) return <div className="container"><LoadingSpinner message="Loading workspaces..." /></div>;

  return (
    <>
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
          <div className="search-box list-search">
            <Search size={15} aria-hidden="true" />
            <input
              type="text"
              placeholder="Search workspaces..."
              aria-label="Search workspaces"
              value={searchTerm}
              onChange={(e) => setSearchTerm(e.target.value)}
            />
          </div>
        </div>

        {error && <LoadError title="Error Loading Workspaces" message={error} onRetry={loadWorkspaces} />}

        {filtered.length === 0 && !error && (
          <LedgerSection title={searchTerm ? 'No matches' : 'No workspaces yet'}>
            <div className="ledger-empty">
              {searchTerm
                ? 'Try a different search term.'
                : 'Create a workspace to organize your routes and collaborate with your team.'}
            </div>
          </LedgerSection>
        )}
        {myWorkspaces.length > 0 && (
          <LedgerSection title="My Workspaces" summary={count(myWorkspaces.length)}>
            <ul className="ledger-rows">{myWorkspaces.map(renderRow)}</ul>
          </LedgerSection>
        )}
        {sharedWorkspaces.length > 0 && (
          <LedgerSection title="Shared with Me" summary={count(sharedWorkspaces.length)}>
            <ul className="ledger-rows">{sharedWorkspaces.map(renderRow)}</ul>
          </LedgerSection>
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
          canManage={!!(myMemberships[membersWorkspace.id]?.is_owner || myMemberships[membersWorkspace.id]?.is_admin)}
          isOwnerViewer={!!myMemberships[membersWorkspace.id]?.is_owner}
          currentUserId={currentUserId}
          onClose={() => setMembersWorkspace(undefined)}
          onMemberCountChange={handleMemberCountChange}
        />
      )}
    </>
  );
};

export default Workspaces;
