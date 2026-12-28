import React, { useCallback, useEffect, useRef, useState } from 'react';
import { Plus, RotateCw, Trash2 } from 'lucide-react';
import { getUserInfo } from '../config/auth';
import { useAlert } from '../contexts/AlertContext';
import { useWorkspace } from '../contexts/WorkspaceContext';
import { useEntitlement } from '../hooks/useEntitlement';
import { ApiKeyDto, ApiKeyWithSecretDto, apiService } from '../services/api';
import ActionsMenu, { MenuAction } from './ActionsMenu';
import { apiAddress, CreateKeyDialog, NewKeyDialog, RotateKeyDialog } from './ApiKeyDialogs';
import LedgerSection, { LoadError } from './LedgerSection';
import LoadingSpinner from './LoadingSpinner';
import Snippet from './conversions/Snippet';
import { errorMessage } from './conversions/validation';
import { UpgradeHint } from './plans/PlanHints';
import './conversions/Conversions.css';
import './ApiKeys.css';

const date = (iso: string): string =>
  new Date(iso).toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' });

const dateAndTime = (iso: string): string =>
  new Date(iso).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' });

const isPast = (iso?: string | null): boolean => !!iso && new Date(iso).getTime() <= Date.now();

const ApiKeys: React.FC = () => {
  const { showConfirm, showToast } = useAlert();
  const { workspaces, currentWorkspaceId } = useWorkspace();
  const { loaded, locked } = useEntitlement('api');
  const [keys, setKeys] = useState<ApiKeyDto[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [rotating, setRotating] = useState<ApiKeyDto | null>(null);
  const [shown, setShown] = useState<ApiKeyWithSecretDto | null>(null);

  const workspace = workspaces.find((ws) => ws.id === currentWorkspaceId);
  const isMember = workspace?.user_role === 'Member';
  const me = getUserInfo().sub;

  // Answers for a workspace the user has left are dropped.
  const latest = useRef(0);
  const load = useCallback(async () => {
    if (!currentWorkspaceId) return;
    const request = ++latest.current;
    setError(null);
    try {
      const list = await apiService.apiKeys.list(currentWorkspaceId);
      if (request === latest.current) setKeys(list);
    } catch (err) {
      if (request === latest.current) setError(errorMessage(err, 'Check your connection and try again.'));
    }
  }, [currentWorkspaceId]);

  useEffect(() => {
    setKeys(null);
    setCreating(false);
    setRotating(null);
    load();
  }, [load]);

  const show = (key: ApiKeyWithSecretDto) => {
    setCreating(false);
    setRotating(null);
    setShown(key);
    load();
  };

  const revoke = async (key: ApiKeyDto) => {
    const confirmed = await showConfirm(
      `Programs that use ${key.name} stop working at once. This can't be undone.`,
      'Revoke API key',
      { confirmLabel: 'Revoke', variant: 'danger' }
    );
    if (!confirmed) return;
    try {
      await apiService.apiKeys.revoke(key.workspace_id, key.id);
      showToast(`${key.name} is revoked`, 'success');
    } catch (err) {
      showToast(errorMessage(err, 'The key could not be revoked. Try again.'), 'error');
    }
    load();
  };

  const actions = (key: ApiKeyDto): MenuAction[] => [
    // The answer shows the secret, so only its creator can rotate a key.
    ...(key.user_id === me && !locked && !isPast(key.expires_at)
      ? [{ key: 'rotate', label: 'Rotate', icon: <RotateCw size={14} aria-hidden="true" />, onSelect: () => setRotating(key) }]
      : []),
    { key: 'revoke', label: 'Revoke', icon: <Trash2 size={14} aria-hidden="true" />, danger: true, onSelect: () => revoke(key) },
  ];

  const createButton = (
    <button type="button" className="btn btn-primary" onClick={() => setCreating(true)}>
      <Plus size={16} aria-hidden="true" />
      Create key
    </button>
  );

  return (
    <div className="container">
      <div className="page-narrow">
        <div className="page-header">
          <div className="page-title-section">
            <h1 className="page-title">API keys</h1>
            <p className="page-subtitle">Let your own programs create links and read statistics in this workspace</p>
          </div>
          {loaded && !locked && !!keys?.length && <div className="page-actions">{createButton}</div>}
        </div>

        {loaded && locked && (
          <UpgradeHint
            entitlement="api"
            message={
              keys?.length
                ? "The API is part of the Pro and Agency plans. These keys are refused until the plan of this workspace's Owner includes it, and work again after that."
                : "The API is part of the Pro and Agency plans. The plan of this workspace's Owner counts."
            }
          />
        )}

        {error ? (
          <LoadError title="The API keys could not be loaded" message={error} onRetry={load} />
        ) : !keys ? (
          <LoadingSpinner message="Loading API keys..." />
        ) : keys.length === 0 ? (
          <div className="empty-state">
            <h3 className="empty-state-title">No API keys yet</h3>
            <p className="empty-state-description">
              A key gives one program access to this workspace, within your role. You can revoke it at any time.
            </p>
            {loaded && !locked && createButton}
          </div>
        ) : (
          <LedgerSection
            title="Keys"
            summary={isMember ? 'You see the keys you created.' : 'All keys of this workspace, whoever created them.'}
          >
            <table className="ledger-table stacks ak-table" role="table">
              <thead>
                <tr role="row">
                  <th role="columnheader">Name</th>
                  <th role="columnheader">Permission</th>
                  <th role="columnheader">Created</th>
                  <th role="columnheader">Expires</th>
                  <th role="columnheader">Last used</th>
                  <th role="columnheader" className="num">Actions</th>
                </tr>
              </thead>
              <tbody>
                {keys.map((key) => (
                  <tr key={key.id} role="row">
                    <td role="cell">
                      <div>
                        <div className="ak-name">{key.name}</div>
                        <div className="ak-prefix">{key.prefix}…</div>
                        {key.previous_works_until && (
                          <div className="ak-note">The key before the rotation works until {dateAndTime(key.previous_works_until)}</div>
                        )}
                      </div>
                    </td>
                    <td role="cell" data-label="Permission">{key.can_write ? 'Read and write' : 'Read-only'}</td>
                    <td role="cell" data-label="Created">
                      <div>
                        {date(key.created_at)}
                        <div className="ak-note ak-creator">by {key.user_id === me ? 'you' : key.creator_email || key.creator_name || 'a member'}</div>
                      </div>
                    </td>
                    <td role="cell" data-label="Expires">
                      {!key.expires_at ? 'Never' : isPast(key.expires_at)
                        ? <span className="status-label wait">Expired</span>
                        : date(key.expires_at)}
                    </td>
                    <td role="cell" data-label="Last used">{key.last_used_at ? dateAndTime(key.last_used_at) : 'Never'}</td>
                    <td role="cell" className="num"><ActionsMenu name={key.name} groups={[{ actions: actions(key) }]} /></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </LedgerSection>
        )}

        <LedgerSection title="Address of the API" summary="The guide's API section explains every request.">
          <Snippet label="address of the API" code={apiAddress()} />
        </LedgerSection>
      </div>

      {creating && workspace && (
        <CreateKeyDialog
          workspaceId={workspace.id}
          workspaceName={workspace.name}
          mayWrite={!isMember}
          onClose={() => setCreating(false)}
          onCreated={show}
        />
      )}
      {rotating && <RotateKeyDialog apiKey={rotating} onClose={() => setRotating(null)} onRotated={show} />}
      {shown && <NewKeyDialog apiKey={shown} onClose={() => setShown(null)} />}
    </div>
  );
};

export default ApiKeys;
