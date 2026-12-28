import React from 'react';
import { Link } from 'react-router-dom';
import StatusLabel from './StatusLabel';

interface Owned {
  owner_id?: string | null;
  owner_email?: string | null;
  owner_blocked: boolean;
}

/** Links to the owner of a domain or workspace, marked when blocked. */
const OwnerLink: React.FC<{ of: Owned; none?: string }> = ({ of, none = '—' }) =>
  of.owner_id ? (
    <span className="row">
      <Link to={`/users/${encodeURIComponent(of.owner_id)}`}>{of.owner_email ?? of.owner_id}</Link>
      {of.owner_blocked && <StatusLabel tone="bad">blocked</StatusLabel>}
    </span>
  ) : (
    <span className="muted">{none}</span>
  );

export default OwnerLink;
