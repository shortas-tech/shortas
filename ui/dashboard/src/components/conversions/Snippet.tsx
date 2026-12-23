import React, { useState } from 'react';

const Snippet: React.FC<{ label: string; code: string }> = ({ label, code }) => {
  const [copied, setCopied] = useState(false);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // Not allowed here; the text can still be selected.
    }
  };

  return (
    <div className="cv-snippet">
      <div className="cv-snippet-head">
        <span>{label}</span>
        <button type="button" className="btn btn-xs btn-outline" onClick={copy} aria-label={`Copy ${label}`}>
          {copied ? 'Copied' : 'Copy'}
        </button>
      </div>
      {/* Focusable, so that the keyboard can scroll it. */}
      {/* eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex */}
      <pre role="region" aria-label={label} tabIndex={0}>{code}</pre>
    </div>
  );
};

export default Snippet;
