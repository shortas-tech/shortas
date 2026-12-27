import React from 'react';

interface SectionHeadProps {
  eyebrow: React.ReactNode;
  title: string;
  /** Id for the heading, when the section is labelled by it */
  titleId?: string;
  /** Marks the whole section as part of the paid plans */
  pro?: boolean;
  /** The summary beside the heading */
  children: React.ReactNode;
}

const SectionHead: React.FC<SectionHeadProps> = ({ eyebrow, title, titleId, pro, children }) => (
  <div className="section-head">
    <div>
      <div className="section-eyebrow-row">
        <span className="section-eyebrow">{eyebrow}</span>
        {pro && <p className="pro-label">Included in Pro and Agency</p>}
      </div>
      <h2 id={titleId} className="section-title">
        {title}
      </h2>
    </div>
    <p className="section-subtitle">{children}</p>
  </div>
);

export default SectionHead;
