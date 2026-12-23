import React from 'react';
import { X } from 'lucide-react';

interface Props {
  /** Applies what was typed; without it, filters apply as they are chosen. */
  onSearch?: () => void;
  /** Absent when no filter is set. */
  onClear?: () => void;
  children: React.ReactNode;
}

/** The search and filters above a list. */
export const Toolbar: React.FC<Props> = ({ onSearch, onClear, children }) => (
  <form
    className="toolbar"
    role="search"
    onSubmit={(e) => {
      e.preventDefault();
      onSearch?.();
    }}
  >
    {children}
    {onSearch && (
      <button type="submit" className="btn btn-primary">
        Search
      </button>
    )}
    {onClear && (
      <button type="button" className="btn" onClick={onClear}>
        <X size={14} aria-hidden="true" /> Clear
      </button>
    )}
  </form>
);

/** A filter that came with the link to the list, and how to drop it. */
export const FilterNote: React.FC<{ role?: string; action: string; onRemove: () => void; children: React.ReactNode }> = ({
  role,
  action,
  onRemove,
  children,
}) => (
  <div className="filter-note" role={role}>
    <span>{children}</span>
    <button type="button" className="link-btn" onClick={onRemove}>
      {action}
    </button>
  </div>
);
