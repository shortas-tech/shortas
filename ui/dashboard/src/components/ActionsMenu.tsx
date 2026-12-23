import React, { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { MoreHorizontal } from 'lucide-react';

export interface MenuAction {
  key: string;
  label: string;
  icon?: React.ReactNode;
  danger?: boolean;
  onSelect: () => void;
}

export interface MenuGroup {
  /** Shown above the group's actions, e.g. "Swap with". */
  heading?: string;
  actions: MenuAction[];
}

interface ActionsMenuProps {
  /** Names the row in the button's accessible label. */
  name: string;
  groups: MenuGroup[];
}

const GAP = 4;

/**
 * A "..." button that opens a row's actions. The button is always visible;
 * clicks inside never reach the row underneath.
 */
const ActionsMenu: React.FC<ActionsMenuProps> = ({ name, groups }) => {
  const [open, setOpen] = useState(false);
  const [pos, setPos] = useState<{ top?: number; bottom?: number; right: number } | null>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);

  const close = useCallback((refocus: boolean) => {
    setOpen(false);
    if (refocus) buttonRef.current?.focus();
  }, []);

  const place = useCallback(() => {
    const rect = buttonRef.current?.getBoundingClientRect();
    if (!rect) return;
    const right = Math.max(GAP, window.innerWidth - rect.right);
    // Open upward near the bottom of the viewport.
    if (rect.bottom + 260 > window.innerHeight && rect.top > 260) {
      setPos({ bottom: window.innerHeight - rect.top + GAP, right });
    } else {
      setPos({ top: rect.bottom + GAP, right });
    }
  }, []);

  useLayoutEffect(() => {
    if (open) place();
    else setPos(null);
  }, [open, place]);

  // Focus the first action once the menu is shown, not each time it moves.
  const shown = open && pos !== null;
  useEffect(() => {
    if (shown) menuRef.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus({ preventScroll: true });
  }, [shown]);

  useEffect(() => {
    if (!open) return;
    const onMouseDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (!menuRef.current?.contains(target) && !buttonRef.current?.contains(target)) close(false);
    };
    const onScroll = (e: Event) => {
      if (menuRef.current && e.target instanceof Node && menuRef.current.contains(e.target)) return;
      // Follow the button: tabbing to it can still be scrolling the page.
      place();
    };
    const onResize = () => close(false);
    document.addEventListener('mousedown', onMouseDown);
    window.addEventListener('scroll', onScroll, true);
    window.addEventListener('resize', onResize);
    return () => {
      document.removeEventListener('mousedown', onMouseDown);
      window.removeEventListener('scroll', onScroll, true);
      window.removeEventListener('resize', onResize);
    };
  }, [open, close, place]);

  const onMenuKeyDown = (e: React.KeyboardEvent) => {
    const items = Array.from(menuRef.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? []);
    const index = items.indexOf(document.activeElement as HTMLElement);
    if (e.key === 'Escape') {
      e.preventDefault();
      // Don't let the page treat this Escape as "leave the view".
      e.nativeEvent.stopImmediatePropagation();
      close(true);
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      items[(index + 1) % items.length]?.focus();
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      items[(index - 1 + items.length) % items.length]?.focus();
    } else if (e.key === 'Home') {
      e.preventDefault();
      items[0]?.focus();
    } else if (e.key === 'End') {
      e.preventDefault();
      items[items.length - 1]?.focus();
    } else if (e.key === 'Tab') {
      close(false);
    }
  };

  const menu = open && pos && createPortal(
    <div
      ref={menuRef}
      role="menu"
      aria-label={`Actions for ${name}`}
      className="action-menu"
      style={{ position: 'fixed', top: pos.top, bottom: pos.bottom, right: pos.right }}
      onKeyDown={onMenuKeyDown}
      onClick={(e) => e.stopPropagation()}
    >
      {groups.filter((g) => g.actions.length > 0).map((group, gi) => (
        <div key={gi} role="group" aria-label={group.heading} className="action-menu-group">
          {group.heading && <div className="app-select-group-header">{group.heading}</div>}
          {group.actions.map((action) => (
            <button
              key={action.key}
              type="button"
              role="menuitem"
              tabIndex={-1}
              className={`action-menu-item${action.danger ? ' danger' : ''}`}
              onClick={() => {
                close(false);
                action.onSelect();
              }}
            >
              {action.icon}
              <span>{action.label}</span>
            </button>
          ))}
        </div>
      ))}
    </div>,
    document.body
  );

  return (
    <>
      <button
        ref={buttonRef}
        type="button"
        className="row-btn"
        aria-label={`Actions for ${name}`}
        aria-haspopup="menu"
        aria-expanded={open}
        title="Actions"
        onClick={(e) => {
          e.stopPropagation();
          setOpen((o) => !o);
        }}
        onKeyDown={(e) => {
          if (e.key === 'ArrowDown' && !open) {
            e.preventDefault();
            setOpen(true);
          }
        }}
      >
        <MoreHorizontal size={16} />
      </button>
      {menu}
    </>
  );
};

export default ActionsMenu;
