import React, { useEffect, useRef, useState } from 'react';
import { AlertCircle, ShieldAlert, ShieldCheck } from 'lucide-react';
import { errorMessage } from '../api';

interface Props {
  /** E.g. "Block route go.acme.com/spring". */
  title: string;
  /** What will happen. */
  consequence: string;
  /** The confirming button's label, e.g. "Block route". */
  action: string;
  danger?: boolean;
  /** Not to be confirmed yet, or not at all. */
  disabled?: boolean;
  /** Applies the change. If it throws, the message is shown and the dialog stays open. */
  onConfirm: () => Promise<void>;
  onClose: () => void;
  /** Details or fields under the consequence. */
  children?: React.ReactNode;
}

const FOCUSABLE = 'a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled)';

/**
 * Asks before a change: nothing is applied until the administrator confirms.
 * Focus stays inside while it is open and then returns to where it was.
 */
const ConfirmDialog: React.FC<Props> = ({ title, consequence, action, danger, disabled, onConfirm, onClose, children }) => {
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  // Read while rendering: a field with autoFocus takes the focus before any effect runs.
  const [opener] = useState(() => document.activeElement);

  useEffect(() => {
    if (!form.current?.contains(document.activeElement)) {
      form.current?.querySelector<HTMLElement>(FOCUSABLE)?.focus();
    }
    return () => {
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    };
  }, [opener]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !busy) onClose();
      if (e.key !== 'Tab' || !form.current) return;
      const items = Array.from(form.current.querySelectorAll<HTMLElement>(FOCUSABLE));
      if (items.length === 0) {
        e.preventDefault();
        return;
      }
      const at = items.indexOf(document.activeElement as HTMLElement);
      if (at === -1 || (e.shiftKey ? at === 0 : at === items.length - 1)) {
        e.preventDefault();
        items[e.shiftKey ? items.length - 1 : 0].focus();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [busy, onClose]);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (disabled) return;
    setBusy(true);
    setError(null);
    try {
      await onConfirm();
      onClose();
    } catch (err) {
      setError(errorMessage(err));
      setBusy(false);
    }
  };

  return (
    <div
      className="dialog-backdrop"
      role="presentation"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !busy) onClose();
      }}
    >
      <form
        ref={form}
        className="dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="dialog-title"
        aria-describedby="dialog-consequence"
        onSubmit={submit}
        onChange={() => setError(null)}
        noValidate
      >
        <div className="dialog-body">
          <div className="dialog-header">
            <div className={danger ? 'dialog-icon dialog-icon-danger' : 'dialog-icon'} aria-hidden="true">
              {danger ? <ShieldAlert size={18} /> : <ShieldCheck size={18} />}
            </div>
            <div className="dialog-title-wrap">
              <h2 id="dialog-title">{title}</h2>
              <p id="dialog-consequence" className="dialog-consequence">
                {consequence}
              </p>
            </div>
          </div>

          {children}

          {error && (
            <div className="alert alert-error" role="alert">
              <AlertCircle size={16} aria-hidden="true" />
              <span>{error}</span>
            </div>
          )}
        </div>

        <div className="dialog-actions">
          <button type="button" className="btn" onClick={onClose} disabled={busy}>
            Cancel
          </button>
          <button type="submit" className={danger ? 'btn btn-danger' : 'btn btn-primary'} disabled={busy || disabled}>
            {busy ? 'Saving…' : action}
          </button>
        </div>
      </form>
    </div>
  );
};

export default ConfirmDialog;
