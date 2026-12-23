import React from 'react';
import { Link } from 'react-router-dom';

/**
 * `text` with a place to wrap after each `/`, `.`, `-` and `=`. It copies unchanged.
 * Browsers put a space there in the name of a link or heading, so give those an `aria-label`.
 */
export const wrapAddress = (text: string): React.ReactNode[] =>
  (text.match(/[^/.\-=]+[/.\-=]*|[/.\-=]+/g) ?? []).flatMap((part, i) => (i === 0 ? [part] : [<wbr key={i} />, part]));

/** A short link, destination, host or key. Never a link by itself: flagged addresses must not open. */
const Address: React.FC<{ children: string; className?: string }> = ({ children, className }) => (
  <span className={className ? `address ${className}` : 'address'}>{wrapAddress(children)}</span>
);

/** An address that opens a page of the panel. */
export const AddressLink: React.FC<{ to: string; children: string; className?: string }> = ({ to, children, className }) => (
  <Link to={to} aria-label={children} className={className ? `address ${className}` : 'address'}>
    {wrapAddress(children)}
  </Link>
);

export default Address;
