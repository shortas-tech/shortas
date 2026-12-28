import { RefObject, useEffect } from 'react';

const FOCUSABLE = 'a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex="0"]';

/**
 * Keeps the keyboard inside an open dialog: focus moves to the dialog (unless
 * one of its fields took it already), Tab stays in it, and closing returns
 * focus to where it was. The dialog element needs tabIndex={-1}.
 */
export function useDialogFocus(ref: RefObject<HTMLElement | null>, open = true) {
  useEffect(() => {
    if (!open) return;
    const dialog = ref.current;
    const before = document.activeElement as HTMLElement | null;
    if (dialog && !dialog.contains(before)) dialog.focus();

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== 'Tab' || !dialog) return;
      const items = Array.from(dialog.querySelectorAll<HTMLElement>(FOCUSABLE));
      const active = document.activeElement;
      // A dropdown's options live outside the dialog and handle Tab themselves.
      if (!items.length || !dialog.contains(active)) return;
      const edge = e.shiftKey ? items[0] : items[items.length - 1];
      if (active === edge || (e.shiftKey && active === dialog)) {
        e.preventDefault();
        (e.shiftKey ? items[items.length - 1] : items[0]).focus();
      }
    };
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('keydown', onKeyDown);
      // An autofocused field is the dialog's own, so there is nothing to go back to.
      if (before?.isConnected) before.focus();
    };
  }, [ref, open]);
}
