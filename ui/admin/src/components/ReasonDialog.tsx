import React, { useState } from 'react';
import ConfirmDialog from './ConfirmDialog';

interface Props {
  title: string;
  consequence: string;
  action: string;
  danger?: boolean;
  onConfirm: (reason: string) => Promise<void>;
  onClose: () => void;
  /** Details above the reason. */
  children?: React.ReactNode;
}

const MAX = 500;

/**
 * Confirms a block, unblock or review with its reason, which the API requires and
 * the audit log keeps.
 */
const ReasonDialog: React.FC<Props> = ({ onConfirm, children, ...dialog }) => {
  const [reason, setReason] = useState('');
  const count = reason.trim().length;

  const confirm = async () => {
    const trimmed = reason.trim();
    if (!trimmed) throw new Error('Enter a reason: it is kept in the audit log.');
    if (trimmed.length > MAX) throw new Error(`Keep the reason to ${MAX} characters.`);
    await onConfirm(trimmed);
  };

  return (
    <ConfirmDialog {...dialog} onConfirm={confirm}>
      {children}
      <div className="field">
        <div className="dialog-label-row">
          <label className="field-label" htmlFor="reason">Reason</label>
          <span className={count > MAX ? 'char-count over' : 'char-count'}>
            {count} / {MAX}
          </span>
        </div>
        <textarea
          id="reason"
          value={reason}
          maxLength={MAX + 50}
          rows={3}
          autoFocus
          onChange={(e) => setReason(e.target.value)}
          placeholder="Shown to administrators only"
        />
      </div>
    </ConfirmDialog>
  );
};

export default ReasonDialog;
