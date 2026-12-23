import React from 'react';

export type Tone = 'good' | 'wait' | 'bad' | 'info';

/** A status as an outlined word. Without a tone it is neutral. */
const StatusLabel: React.FC<{ tone?: Tone; title?: string; children: React.ReactNode }> = ({ tone, title, children }) => (
  <span className={tone ? `status-label ${tone}` : 'status-label'} title={title}>
    {children}
  </span>
);

export default StatusLabel;
