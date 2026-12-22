import React from 'react';
import { DnsStatus } from '../api';
import { DNS_LABELS } from '../dns';

const CLASS: Record<DnsStatus, string> = {
  verified: 'badge badge-ok',
  failed: 'badge badge-danger',
  pending: 'badge badge-warn',
  shared: 'badge badge-neutral',
};

const DnsBadge: React.FC<{ status: DnsStatus }> = ({ status }) => (
  <span className={CLASS[status]}>
    {status !== 'shared' && <span className="badge-dot" aria-hidden="true" />}
    {DNS_LABELS[status]}
  </span>
);

export default DnsBadge;
