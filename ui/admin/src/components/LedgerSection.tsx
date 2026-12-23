import React from 'react';

interface Props {
  /** Names the section for assistive technology. */
  id: string;
  title: string;
  /** A short line beside the title. */
  summary?: React.ReactNode;
  /** On the right. */
  controls?: React.ReactNode;
  children: React.ReactNode;
}

/** A page section: a heavy rule, a heading with its controls, then the content. */
const LedgerSection: React.FC<Props> = ({ id, title, summary, controls, children }) => (
  <section className="ledger-section" aria-labelledby={id}>
    <div className="ledger-head">
      <div className="ledger-head-text">
        <h2 className="ledger-title" id={id}>
          {title}
        </h2>
        {summary !== undefined && <span className="ledger-summary">{summary}</span>}
      </div>
      {controls && <div className="ledger-controls">{controls}</div>}
    </div>
    {children}
  </section>
);

export default LedgerSection;
