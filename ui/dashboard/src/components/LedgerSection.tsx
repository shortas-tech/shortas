import React from 'react';
import { RefreshCw } from 'lucide-react';

interface LedgerSectionProps {
  title: React.ReactNode;
  /** A short line beside the title. */
  summary?: React.ReactNode;
  /** The section's name for screen readers; a labelled section is a region. */
  label?: string;
  /** Buttons, filters or a legend, on the right. */
  controls?: React.ReactNode;
  /** The section keeps its content, dimmed, while the next loads. */
  busy?: boolean;
  id?: string;
  className?: string;
  children: React.ReactNode;
}

/** A page section: a heavy rule, a heading with its controls, then the content. */
const LedgerSection: React.FC<LedgerSectionProps> = ({
  title,
  summary,
  label,
  controls,
  busy = false,
  id,
  className,
  children,
}) => (
  <section id={id} className={`ledger-section${className ? ` ${className}` : ''}`} aria-label={label}>
    <div className="ledger-head">
      <div className="ledger-head-text">
        <h3 className="ledger-title">{title}</h3>
        {summary && <p className="ledger-summary">{summary}</p>}
      </div>
      {controls && <div className="ledger-controls">{controls}</div>}
    </div>
    <div className={busy ? 'content-refreshing' : undefined} aria-busy={busy}>
      {children}
    </div>
  </section>
);

export default LedgerSection;

/** What a page shows when its data could not be loaded. */
export const LoadError: React.FC<{ title: string; message: React.ReactNode; onRetry: () => void }> = ({
  title,
  message,
  onRetry,
}) => (
  <div className="load-error" role="alert">
    <h3 className="ledger-title">{title}</h3>
    <p>{message}</p>
    <button type="button" className="btn btn-primary" onClick={onRetry}>
      <RefreshCw size={16} aria-hidden="true" />
      Retry
    </button>
  </div>
);
