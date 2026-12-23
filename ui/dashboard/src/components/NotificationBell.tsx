import React, { useCallback, useEffect, useRef, useState } from 'react';
import { Bell, Check, X } from 'lucide-react';
import { apiService, NotificationDto } from '../services/api';
import { useAlert } from '../contexts/AlertContext';
import { useWorkspace } from '../contexts/WorkspaceContext';
import './NotificationBell.css';

const POLL_INTERVAL_MS = 30000;

// An invitation is any notification that carries the invitation to answer;
// accept/decline need that id. Others (e.g. "Bob joined") carry none.
const invitationIdOf = (n: NotificationDto): string | undefined =>
  n.payload?.invitation_id || n.payload?.invitationId;

const describeNotification = (n: NotificationDto): string => {
  if (n.renderedText) {
    return n.renderedText;
  }
  // Fallback for notifications created before backend template rendering
  // existed (or any sent outside the templating pipeline).
  if (n.type === 'WorkspaceInvite') {
    const workspaceName = n.payload?.workspace_name || n.payload?.workspaceName || 'a workspace';
    const inviterName = n.payload?.inviter_name || n.payload?.inviterName || 'Someone';
    const role = n.payload?.role === 'Member' ? 'User' : n.payload?.role || 'Member';
    return `${inviterName} invited you to join "${workspaceName}" as ${role}`;
  }
  return n.type;
};

const NotificationBell: React.FC = () => {
  const { showToast } = useAlert();
  const { refreshWorkspaces } = useWorkspace();
  const [notifications, setNotifications] = useState<NotificationDto[]>([]);
  const [open, setOpen] = useState(false);
  const [busyId, setBusyId] = useState<string | null>(null);
  const wrapperRef = useRef<HTMLDivElement>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);

  const load = useCallback(async () => {
    try {
      const data = await apiService.notifications.list();
      setNotifications(data);
    } catch {
      // Silent - don't interrupt the dashboard over a notification fetch failure.
    }
  }, []);

  useEffect(() => {
    load();
    const interval = setInterval(load, POLL_INTERVAL_MS);
    return () => clearInterval(interval);
  }, [load]);

  useEffect(() => {
    const onClickOutside = (e: MouseEvent) => {
      if (wrapperRef.current && !wrapperRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener('mousedown', onClickOutside);
    return () => document.removeEventListener('mousedown', onClickOutside);
  }, []);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      setOpen(false);
      buttonRef.current?.focus();
    };
    document.addEventListener('keydown', onKeyDown);
    return () => document.removeEventListener('keydown', onKeyDown);
  }, [open]);

  const unreadCount = notifications.filter((n) => n.status === 'Unread').length;

  const dismiss = (id: string) => setNotifications((prev) => prev.filter((n) => n.id !== id));

  const handleAccept = async (n: NotificationDto) => {
    const invitationId = invitationIdOf(n);
    if (!invitationId) return;
    setBusyId(n.id);
    try {
      await apiService.invitations.accept(invitationId);
      dismiss(n.id);
      await refreshWorkspaces();
      showToast('Invitation accepted', 'success');
    } catch (err: any) {
      showToast(err.response?.data?.message || 'Failed to accept invitation', 'error');
    } finally {
      setBusyId(null);
    }
  };

  const handleDecline = async (n: NotificationDto) => {
    const invitationId = invitationIdOf(n);
    if (!invitationId) return;
    setBusyId(n.id);
    try {
      await apiService.invitations.decline(invitationId);
      dismiss(n.id);
    } catch (err: any) {
      showToast(err.response?.data?.message || 'Failed to decline invitation', 'error');
    } finally {
      setBusyId(null);
    }
  };

  const handleOpen = () => {
    if (!open) {
      markAllRead();
    }
    setOpen((v) => !v);
  };

  // Opening the panel reads every unread notification, whatever its kind, so
  // the badge means "new since you last looked". Invitations stay answerable
  // from the list. Failures are silent: the next poll shows the server's state.
  const markAllRead = () => {
    const toRead = notifications.filter((n) => n.status === 'Unread');
    if (toRead.length === 0) return;
    const ids = new Set(toRead.map((n) => n.id));
    setNotifications((prev) => prev.map((n) => (ids.has(n.id) ? { ...n, status: 'Read' as const } : n)));
    toRead.forEach((n) => {
      Promise.resolve()
        .then(() => apiService.notifications.markRead(n.id))
        .catch(() => {});
    });
  };

  return (
    <div className="nb-wrapper" ref={wrapperRef}>
      <button
        ref={buttonRef}
        type="button"
        className="nb-button"
        onClick={handleOpen}
        title="Notifications"
        aria-label={unreadCount > 0 ? `Notifications, ${unreadCount} new` : 'Notifications'}
        aria-expanded={open}
      >
        <Bell size={16} />
        {unreadCount > 0 && <span className="nb-badge">{unreadCount > 9 ? '9+' : unreadCount}</span>}
      </button>

      {open && (
        <div className="nb-panel">
          <div className="nb-panel-header">Notifications</div>
          {notifications.length === 0 ? (
            <div className="nb-empty">You're all caught up.</div>
          ) : (
            notifications.map((n) => {
              const isInvite = !!invitationIdOf(n) && n.status !== 'Actioned';
              const isBusy = busyId === n.id;
              return (
                <div key={n.id} className="nb-item">
                  <div className="nb-item-text">{describeNotification(n)}</div>
                  {isInvite && (
                    <div className="nb-item-actions">
                      <button
                        className="btn btn-primary btn-sm"
                        disabled={isBusy}
                        onClick={() => handleAccept(n)}
                      >
                        <Check size={12} />
                        Accept
                      </button>
                      <button
                        className="btn btn-outline btn-sm"
                        disabled={isBusy}
                        onClick={() => handleDecline(n)}
                      >
                        <X size={12} />
                        Decline
                      </button>
                    </div>
                  )}
                </div>
              );
            })
          )}
        </div>
      )}
    </div>
  );
};

export default NotificationBell;
