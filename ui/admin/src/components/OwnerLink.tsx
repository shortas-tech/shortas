import React from 'react';
import { Link } from 'react-router-dom';

interface Owned {
  ownerId?: string | null;
  ownerEmail?: string | null;
  ownerBlocked: boolean;
}

/** Links to the owner of a domain or workspace, marked when blocked. */
const OwnerLink: React.FC<{ of: Owned; none?: string }> = ({ of, none = '—' }) =>
  of.ownerId ? (
    <span className="cell-row">
      <Link to={`/users/${encodeURIComponent(of.ownerId)}`}>{of.ownerEmail ?? of.ownerId}</Link>
      {of.ownerBlocked && <span className="badge badge-danger">blocked</span>}
    </span>
  ) : (
    <span className="muted">{none}</span>
  );

export default OwnerLink;
