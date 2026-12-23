import React, { useEffect, useId, useRef } from 'react';
import { X } from 'lucide-react';
import { useDialogFocus } from '../hooks/useDialogFocus';

interface DialogProps {
  title: React.ReactNode;
  /** Leave it out for a dialog that only its own button closes. */
  onClose?: () => void;
  /** While true, nothing closes the dialog. */
  busy?: boolean;
  width?: number;
  footer?: React.ReactNode;
  children: React.ReactNode;
}

/** A dialog over the page. Escape, the backdrop and the X close it. */
const Dialog: React.FC<DialogProps> = ({ title, onClose, busy = false, width = 500, footer, children }) => {
  const titleId = useId();
  const ref = useRef<HTMLDivElement>(null);
  const close = busy ? undefined : onClose;
  useDialogFocus(ref);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      // An open dropdown or a confirmation on top takes this Escape.
      if (document.querySelector('.app-select-menu, .alert-msgbox')) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      close?.();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [close]);

  return (
    <div className="modal-overlay" onClick={close}>
      <div
        ref={ref}
        className="modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        tabIndex={-1}
        style={{ maxWidth: width }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <h3 id={titleId}>{title}</h3>
          {onClose && (
            <button type="button" className="modal-close" aria-label="Close dialog" onClick={close}>
              <X size={16} aria-hidden="true" />
            </button>
          )}
        </div>
        <div className="modal-body">{children}</div>
        {footer && <div className="modal-footer">{footer}</div>}
      </div>
    </div>
  );
};

export default Dialog;
