import React, { useState, useRef, useEffect, useLayoutEffect, useCallback } from 'react';
import { createPortal } from 'react-dom';
import { ChevronDown, Check } from 'lucide-react';

export interface DropdownOption {
  value: string;
  label: string;
  /** Section header to render above this option when it differs from the
   * previous option's group (options must already be sorted by group). */
  group?: string;
}

interface DropdownProps {
  value: string;
  options: DropdownOption[];
  onChange: (value: string) => void;
  icon?: React.ReactNode;
  placeholder?: string;
  /** The field's name for screen readers, said before the current choice. */
  label?: string;
  disabled?: boolean;
  error?: boolean;
  /** Smaller footprint for dense contexts (e.g. the conditional-routing rule builder). */
  compact?: boolean;
  /** Stretch to fill its container, like a native block-level <select>. */
  block?: boolean;
  align?: 'left' | 'right';
  className?: string;
  style?: React.CSSProperties;
  emptyMessage?: string;
  /** Show a search box at the top of the menu that narrows the options by label. */
  searchable?: boolean;
  searchPlaceholder?: string;
  /** Search on the server instead: called with the typed text (and with ''
   * when the menu closes); the caller then passes the matching options. */
  onSearch?: (query: string) => void;
  /** A server search is in flight. */
  searching?: boolean;
}

const MENU_MAX_HEIGHT = 320;
const MENU_GAP = 6;

interface MenuPosition {
  top?: number;
  bottom?: number;
  left?: number;
  right?: number;
  minWidth: number;
}

/**
 * Styled replacement for a native <select>, matching the topbar workspace
 * switcher's look everywhere: a button trigger (icon + current label +
 * chevron) opening a floating menu with a checkmark on the active option.
 *
 * The menu is rendered in a portal (document.body) and positioned with
 * `position: fixed` from the trigger's actual screen coordinates, so it's
 * never clipped by a scrollable/overflow-constrained ancestor (e.g. a
 * modal body or a form panel) the way a plain `position: absolute` child
 * would be.
 */
const Dropdown: React.FC<DropdownProps> = ({
  value,
  options,
  onChange,
  icon,
  placeholder = 'Select…',
  label,
  disabled,
  error,
  compact,
  block,
  align = 'left',
  className,
  style,
  emptyMessage = 'No options',
  searchable,
  searchPlaceholder = 'Search…',
  onSearch,
  searching,
}) => {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [menuPos, setMenuPos] = useState<MenuPosition | null>(null);
  const wrapperRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  // With a server search the options are the results, which need not include
  // the selected value: keep showing the label it had when last seen.
  const seenLabel = useRef<DropdownOption | undefined>(undefined);
  const found = options.find((o) => o.value === value);
  if (found) seenLabel.current = found;
  const current = found ?? (seenLabel.current?.value === value ? seenLabel.current : undefined);
  const needle = query.trim().toLowerCase();
  const shown = searchable && needle && !onSearch ? options.filter((o) => o.label.toLowerCase().includes(needle)) : options;
  const onSearchRef = useRef(onSearch);
  onSearchRef.current = onSearch;

  const queryRef = useRef('');
  const search = (q: string) => {
    queryRef.current = q;
    setQuery(q);
    onSearchRef.current?.(q);
  };

  // Each opening starts with an empty search.
  useEffect(() => {
    if (open || !queryRef.current) return;
    queryRef.current = '';
    setQuery('');
    onSearchRef.current?.('');
  }, [open]);

  const choose = (v: string) => {
    onChange(v);
    setOpen(false);
    triggerRef.current?.focus();
  };

  // The menu is a portal at the end of the page, so Tab would not reach it:
  // focus moves into it on opening, and the arrow keys move between options.
  const positioned = menuPos !== null;
  useEffect(() => {
    if (!open || !positioned || searchable) return;
    const items = menuRef.current;
    const target = items?.querySelector<HTMLElement>('.app-select-item-active') ?? items?.querySelector<HTMLElement>('.app-select-item');
    target?.focus({ preventScroll: true });
    target?.scrollIntoView?.({ block: 'nearest' });
  }, [open, positioned, searchable]);

  const moveFocus = (e: React.KeyboardEvent) => {
    if (e.key === 'Tab') {
      setOpen(false);
      triggerRef.current?.focus();
      return;
    }
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key)) return;
    const fromSearch = e.target instanceof HTMLInputElement;
    if (fromSearch && (e.key === 'Home' || e.key === 'End')) return;
    const items = Array.from(menuRef.current?.querySelectorAll<HTMLElement>('.app-select-item') ?? []);
    if (!items.length) return;
    e.preventDefault();
    const at = items.indexOf(document.activeElement as HTMLElement);
    const next =
      e.key === 'Home' ? 0
      : e.key === 'End' ? items.length - 1
      : e.key === 'ArrowDown' ? Math.min(at + 1, items.length - 1)
      : Math.max(at - 1, 0);
    items[next].focus();
  };

  const updatePosition = useCallback(() => {
    const btn = triggerRef.current;
    if (!btn) return;
    const rect = btn.getBoundingClientRect();
    // Flip upward when there isn't room below but there is above — anchor
    // via `bottom` in that case so the menu grows up from the trigger
    // instead of overlapping it (we cap height with CSS, not a measured
    // actual height, so we can't just offset `top` by the menu's height).
    const openUpward = rect.bottom + MENU_GAP + MENU_MAX_HEIGHT > window.innerHeight && rect.top > MENU_MAX_HEIGHT;
    const base: MenuPosition = { minWidth: rect.width };
    if (openUpward) {
      base.bottom = window.innerHeight - rect.top + MENU_GAP;
    } else {
      base.top = rect.bottom + MENU_GAP;
    }
    if (align === 'right') {
      base.right = window.innerWidth - rect.right;
    } else {
      base.left = rect.left;
    }
    setMenuPos(base);
  }, [align]);

  useLayoutEffect(() => {
    if (open) updatePosition();
  }, [open, updatePosition]);

  // Keep the menu inside the viewport: a right-aligned menu wider than the
  // space to the trigger's left (e.g. on a phone) would run off the screen.
  useLayoutEffect(() => {
    const menuEl = menuRef.current;
    if (!menuPos || !menuEl) return;
    const box = menuEl.getBoundingClientRect();
    const margin = MENU_GAP;
    if (box.left < margin) {
      menuEl.style.left = `${margin}px`;
      menuEl.style.right = 'auto';
    } else if (box.right > window.innerWidth - margin) {
      menuEl.style.right = `${margin}px`;
      menuEl.style.left = 'auto';
    }
  });

  useEffect(() => {
    const onClickOutside = (e: MouseEvent) => {
      const target = e.target as Node;
      const insideTrigger = wrapperRef.current?.contains(target);
      const insideMenu = menuRef.current?.contains(target);
      if (!insideTrigger && !insideMenu) {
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
      triggerRef.current?.focus();
    };
    // Close on scroll/resize rather than trying to track a moving trigger —
    // simpler and matches how most floating menus behave. Scrolling the
    // menu's own option list is not an "outside" scroll, though — a long
    // list (e.g. the country picker) needs to stay open while scrolled.
    const onScroll = (e: Event) => {
      if (menuRef.current && e.target instanceof Node && menuRef.current.contains(e.target)) {
        return;
      }
      setOpen(false);
    };
    const onResize = () => setOpen(false);
    document.addEventListener('keydown', onKeyDown);
    window.addEventListener('scroll', onScroll, true);
    window.addEventListener('resize', onResize);
    return () => {
      document.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('scroll', onScroll, true);
      window.removeEventListener('resize', onResize);
    };
  }, [open]);

  const sizeClass = compact ? 'btn-xs' : 'btn-sm';
  const iconSize = compact ? 12 : 14;

  const menu = open && menuPos && createPortal(
    <div
      ref={menuRef}
      className="app-select-menu"
      onKeyDown={moveFocus}
      style={{
        position: 'fixed',
        top: menuPos.top,
        bottom: menuPos.bottom,
        left: menuPos.left,
        right: menuPos.right,
        minWidth: menuPos.minWidth,
      }}
    >
      {searchable && (
        <div className="app-select-search">
          <input
            type="search"
            className="form-control form-control-sm"
            placeholder={searchPlaceholder}
            aria-label={searchPlaceholder}
            value={query}
            autoFocus
            onChange={(e) => search(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && shown.length) {
                e.preventDefault();
                choose(shown[0].value);
              }
            }}
          />
        </div>
      )}
      {shown.length === 0 ? (
        <div className="app-select-empty">{searching ? 'Searching…' : needle ? 'No matches' : emptyMessage}</div>
      ) : (
        shown.map((opt, i) => {
          const showGroupHeader = opt.group && opt.group !== shown[i - 1]?.group;
          return (
            <React.Fragment key={opt.value}>
              {showGroupHeader && <div className="app-select-group-header">{opt.group}</div>}
              <button
                type="button"
                className={`app-select-item ${opt.value === value ? 'app-select-item-active' : ''}`}
                aria-current={opt.value === value || undefined}
                onClick={() => choose(opt.value)}
              >
                <span>{opt.label}</span>
                {opt.value === value && <Check size={14} />}
              </button>
            </React.Fragment>
          );
        })
      )}
    </div>,
    document.body
  );

  return (
    <div
      ref={wrapperRef}
      className={`app-select ${block ? 'app-select-block' : ''} ${className || ''}`}
      style={style}
    >
      <button
        ref={triggerRef}
        type="button"
        className={`btn btn-outline ${sizeClass} app-select-trigger ${error ? 'app-select-error' : ''}`}
        onClick={() => !disabled && setOpen((o) => !o)}
        disabled={disabled}
        aria-expanded={open}
        aria-label={label ? `${label}: ${current?.label ?? placeholder}` : undefined}
      >
        {icon}
        <span className={`app-select-trigger-label ${!current ? 'app-select-placeholder' : ''}`}>
          {current?.label ?? placeholder}
        </span>
        <ChevronDown size={iconSize} className={`app-select-chevron ${open ? 'app-select-chevron-open' : ''}`} />
      </button>

      {menu}
    </div>
  );
};

export default Dropdown;
