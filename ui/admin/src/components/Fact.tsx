import React from 'react';

/** One line of a `<dl className="facts">`. */
const Fact: React.FC<{ term: string; children: React.ReactNode }> = ({ term, children }) => (
  <div className="fact">
    <dt>{term}</dt>
    <dd>{children}</dd>
  </div>
);

export default Fact;
