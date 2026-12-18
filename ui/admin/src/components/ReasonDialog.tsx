import React, { useState } from 'react';
import { errorMessage } from '../api';

interface Props {
  /** E.g. "Block route go.acme.com/spring". */
  title: string;
  /** What will happen, shown above the reason. */
  consequence: string;
  /** The confirming button's label, e.g. "Block route". */
  action: string;
  danger?: boolean;
  onConfirm: (reason: string) => Promise<void>;
  onClose: () => void;
}

const MAX = 500;

/**
 * Asks for the reason of a block or unblock, which the API requires and the
 * audit log keeps, and is itself the confirmation: nothing is applied until
 * the administrator confirms with a reason.
 */
const ReasonDialog: React.FC<Props> = ({ title, consequence, action, danger, onConfirm, onClose }) => {
  const [reason, setReason] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = reason.trim();
    if (!trimmed) {
      setError('Enter a reason: it is kept in the audit log.');
      return;
    }
    if (trimmed.length > MAX) {
      setError(`Keep the reason to ${MAX} characters.`);
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await onConfirm(trimmed);
      onClose();
    } catch (err) {
      setError(errorMessage(err));
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" role="presentation">
      <form className="dialog" role="dialog" aria-modal="true" aria-labelledby="reason-title" onSubmit={submit} noValidate>
        <h2 id="reason-title">{title}</h2>
        <p>{consequence}</p>
        <label htmlFor="reason">Reason</label>
        <textarea
          id="reason"
          value={reason}
          maxLength={MAX + 50}
          rows={3}
          autoFocus
          onChange={(e) => setReason(e.target.value)}
          placeholder="Shown to administrators only"
        />
        {error && (
          <p className="form-error" role="alert">
            {error}
          </p>
        )}
        <div className="dialog-actions">
          <button type="button" className="btn" onClick={onClose} disabled={busy}>
            Cancel
          </button>
          <button type="submit" className={danger ? 'btn btn-danger' : 'btn btn-primary'} disabled={busy}>
            {busy ? 'Saving…' : action}
          </button>
        </div>
      </form>
    </div>
  );
};

export default ReasonDialog;
