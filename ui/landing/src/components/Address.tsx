import React from 'react';

// Before a dot, an @ or a single slash, but not inside "https://".
const BREAKS = /(?=[.@])|\b(?=\/)/;

/** A web or email address that wraps before a separator, never inside a word. */
const Address: React.FC<{ children: string }> = ({ children }) => (
  <>
    {children.split(BREAKS).map((part, index) => (
      <React.Fragment key={index}>
        {index > 0 && <wbr />}
        {part}
      </React.Fragment>
    ))}
  </>
);

export default Address;
