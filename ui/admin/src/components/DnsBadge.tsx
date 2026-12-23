import React from 'react';
import { DnsStatus } from '../api';
import { DNS_LABELS } from '../dns';
import StatusLabel, { Tone } from './StatusLabel';

const TONE: Record<DnsStatus, Tone | undefined> = {
  verified: 'good',
  failed: 'bad',
  pending: 'wait',
  shared: undefined,
};

const DnsBadge: React.FC<{ status: DnsStatus }> = ({ status }) => (
  <StatusLabel tone={TONE[status]}>{DNS_LABELS[status]}</StatusLabel>
);

export default DnsBadge;
