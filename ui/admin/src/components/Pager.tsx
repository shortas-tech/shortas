import React from 'react';
import { ChevronLeft, ChevronRight, ChevronsLeft } from 'lucide-react';

export interface PagerProps {
  /** The rows shown, e.g. "51–100"; absent when their position is unknown. */
  range?: string;
  loading?: boolean;
  /** Each is absent when there is no such page. */
  first?: () => void;
  previous?: () => void;
  next?: () => void;
}

/** Moves through a table's pages. Shows nothing when there is only one. */
const Pager: React.FC<PagerProps & { label: string }> = ({ label, range, loading, first, previous, next }) => {
  if (!first && !previous && !next) return null;
  return (
    <nav className="pager" aria-label={`${label} pages`}>
      <span className="pager-range" aria-live="polite">
        {range}
      </span>
      <div className="pager-buttons">
        {first ? (
          <button type="button" className="btn btn-sm" onClick={first} disabled={loading}>
            <ChevronsLeft size={14} aria-hidden="true" /> First page
          </button>
        ) : (
          <button type="button" className="btn btn-sm" onClick={previous} disabled={loading || !previous}>
            <ChevronLeft size={14} aria-hidden="true" /> Previous
          </button>
        )}
        <button type="button" className="btn btn-sm" onClick={next} disabled={loading || !next}>
          Next <ChevronRight size={14} aria-hidden="true" />
        </button>
      </div>
    </nav>
  );
};

export default Pager;
