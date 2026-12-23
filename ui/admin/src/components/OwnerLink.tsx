import React from 'react';
import { Link } from 'react-router-dom';
import StatusLabel from './StatusLabel';

interface Owned {
  ownerId?: string | null;
  ownerEmail?: string | null;
  ownerBlocked: boolean;
}

/** Links to the owner of a domain or workspace, marked when blocked. */
const OwnerLink: React.FC<{ of: Owned; none?: string }> = ({ of, none = '—' }) =>
  of.ownerId ? (
    <span className="row">
      <Link to={`/users/${encodeURIComponent(of.ownerId)}`}>{of.ownerEmail ?? of.ownerId}</Link>
      {of.ownerBlocked && <StatusLabel tone="bad">blocked</StatusLabel>}
    </span>
  ) : (
    <span className="muted">{none}</span>
  );

export default OwnerLink;
