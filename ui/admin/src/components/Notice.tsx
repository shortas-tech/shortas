import React, { useEffect, useRef } from 'react';
import { Tone } from './StatusLabel';

interface Props {
  tone: Tone;
  /** `alert` interrupts a screen reader, `status` waits; leave it out for what was there all along. */
  role?: 'alert' | 'status';
  /** Moves the focus here when it becomes true: what had it is going away. */
  takeFocus?: boolean;
  /** On the right. */
  action?: React.ReactNode;
  children: React.ReactNode;
}

/** A message on the page. */
const Notice: React.FC<Props> = ({ tone, role, takeFocus = false, action, children }) => {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (takeFocus) ref.current?.focus();
  }, [takeFocus]);
  return (
    <div ref={ref} className={`notice ${tone}`} role={role} tabIndex={takeFocus ? -1 : undefined}>
      <div className="notice-text">{children}</div>
      {action}
    </div>
  );
};

export default Notice;
