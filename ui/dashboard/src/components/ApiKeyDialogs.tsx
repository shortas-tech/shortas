import React, { useState } from 'react';
import { ApiKeyDto, ApiKeyWithSecretDto, apiService } from '../services/api';
import { getProxyApiUrl } from '../config/runtimeEnv';
import Dialog from './Dialog';
import Snippet from './conversions/Snippet';
import { errorMessage } from './conversions/validation';

/** The address programs call, without `/public/v1`. */
export const apiAddress = (): string => getProxyApiUrl().replace(/\/+$/, '');

/** Today where the user is, as an input of type date has it. */
const today = (): string => {
  const now = new Date();
  return new Date(now.getTime() - now.getTimezoneOffset() * 60_000).toISOString().slice(0, 10);
};

interface CreateProps {
  workspaceId: string;
  workspaceName: string;
  /** Members can only create read-only keys. */
  mayWrite: boolean;
  onClose: () => void;
  onCreated: (key: ApiKeyWithSecretDto) => void;
}

export const CreateKeyDialog: React.FC<CreateProps> = ({ workspaceId, workspaceName, mayWrite, onClose, onCreated }) => {
  const [name, setName] = useState('');
  const [canWrite, setCanWrite] = useState(false);
  const [lastDay, setLastDay] = useState('');
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (saving) return;
    if (!name.trim()) {
      setError('Enter a name for the key.');
      return;
    }
    setSaving(true);
    setError(null);
    try {
      onCreated(await apiService.apiKeys.create(workspaceId, {
        name: name.trim(),
        can_write: canWrite,
        // The key works until the end of that day, where the user is.
        ...(lastDay && { expires_at: new Date(`${lastDay}T23:59:59`).toISOString() }),
      }));
    } catch (err) {
      setError(errorMessage(err, 'The key could not be created. Try again.'));
      setSaving(false);
    }
  };

  return (
    <Dialog
      title="Create API key"
      width={480}
      busy={saving}
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn btn-outline" onClick={onClose} disabled={saving}>Cancel</button>
          <button type="submit" form="create-api-key" className="btn btn-primary" disabled={saving}>
            {saving ? 'Creating...' : 'Create key'}
          </button>
        </>
      }
    >
      <form id="create-api-key" className="dialog-fields" onSubmit={submit} noValidate>
        {error && <div className="alert alert-error" role="alert">{error}</div>}
        <p className="field-hint">The key works only in the workspace {workspaceName}, and acts as you.</p>
        <div className="field">
          <label className="field-label" htmlFor="api-key-name">Name</label>
          <input
            id="api-key-name"
            className="form-control"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="Newsletter, Shop, ..."
            maxLength={100}
            autoFocus
            disabled={saving}
          />
        </div>
        <fieldset className="ak-choices" disabled={saving}>
          <legend className="field-label">Permission</legend>
          <label className="ak-choice">
            <input type="radio" className="radio" name="api-key-permission" checked={!canWrite} onChange={() => setCanWrite(false)} />
            <span>Read-only<small>Read links, statistics and conversions</small></span>
          </label>
          {mayWrite ? (
            <label className="ak-choice">
              <input type="radio" className="radio" name="api-key-permission" checked={canWrite} onChange={() => setCanWrite(true)} />
              <span>Read and write<small>Also create, edit and delete links</small></span>
            </label>
          ) : (
            <p className="field-hint">Your role in this workspace allows only read-only keys.</p>
          )}
        </fieldset>
        <div className="field">
          <label className="field-label" htmlFor="api-key-expiry">Last day (optional)</label>
          <input
            id="api-key-expiry"
            className="form-control"
            type="date"
            min={today()}
            value={lastDay}
            onChange={(e) => setLastDay(e.target.value)}
            disabled={saving}
          />
          <p className="field-hint">Without one, the key works until you revoke it.</p>
        </div>
      </form>
    </Dialog>
  );
};

interface RotateProps {
  apiKey: ApiKeyDto;
  onClose: () => void;
  onRotated: (key: ApiKeyWithSecretDto) => void;
}

export const RotateKeyDialog: React.FC<RotateProps> = ({ apiKey, onClose, onRotated }) => {
  const [stopOldNow, setStopOldNow] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const rotate = async () => {
    setSaving(true);
    setError(null);
    try {
      onRotated(await apiService.apiKeys.rotate(apiKey.workspace_id, apiKey.id, stopOldNow));
    } catch (err) {
      setError(errorMessage(err, 'The key could not be rotated. Try again.'));
      setSaving(false);
    }
  };

  return (
    <Dialog
      title={`Rotate ${apiKey.name}`}
      width={480}
      busy={saving}
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn btn-outline" onClick={onClose} disabled={saving}>Cancel</button>
          <button type="button" className="btn btn-primary" onClick={rotate} disabled={saving}>
            {saving ? 'Rotating...' : 'Rotate key'}
          </button>
        </>
      }
    >
      <div className="dialog-fields">
        {error && <div className="alert alert-error" role="alert">{error}</div>}
        <p className="field-hint">You get a new key with the same name, permission and expiry.</p>
        {apiKey.previous_works_until && (
          <p className="field-hint">This key was rotated less than 24 hours ago. The key from before that stops now.</p>
        )}
        <fieldset className="ak-choices" disabled={saving}>
          <legend className="field-label">The current key</legend>
          <label className="ak-choice">
            <input type="radio" className="radio" name="api-key-old" checked={!stopOldNow} onChange={() => setStopOldNow(false)} />
            <span>Keep it for 24 hours<small>Gives you time to put the new key into your programs</small></span>
          </label>
          <label className="ak-choice">
            <input type="radio" className="radio" name="api-key-old" checked={stopOldNow} onChange={() => setStopOldNow(true)} />
            <span>Stop it now<small>Choose this if someone else may have seen it</small></span>
          </label>
        </fieldset>
      </div>
    </Dialog>
  );
};

/** The only place a key is shown. It is kept in memory until closed. */
export const NewKeyDialog: React.FC<{ apiKey: ApiKeyWithSecretDto; onClose: () => void }> = ({ apiKey, onClose }) => (
  <Dialog
    title={`Your key: ${apiKey.name}`}
    width={600}
    footer={<button type="button" className="btn btn-primary" onClick={onClose}>I have copied it</button>}
  >
    <div className="alert alert-warning">
      Copy it now. It is shown only once. Use it on your servers and never in a web page or app.
    </div>
    <div className="ak-secret"><Snippet label="API key" code={apiKey.key} /></div>
    <Snippet label="address of the API" code={apiAddress()} />
  </Dialog>
);
