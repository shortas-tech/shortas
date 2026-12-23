import React from 'react';
import { ArrowDown, ArrowUp } from 'lucide-react';
import { ChangeModifier } from '../conversions/analyticsFormat';

/**
 * A change against the preceding period. The arrow says which way the figure
 * went; the colour says whether that is good.
 */
const Change: React.FC<{ text: string; mod: ChangeModifier }> = ({ text, mod }) => (
  <span className={`change${mod === 'positive' ? ' up' : mod === 'negative' ? ' down' : ''}`}>
    {text.startsWith('+') && <ArrowUp size={12} aria-hidden="true" />}
    {text.startsWith('-') && <ArrowDown size={12} aria-hidden="true" />}
    {text}
  </span>
);

export default Change;
