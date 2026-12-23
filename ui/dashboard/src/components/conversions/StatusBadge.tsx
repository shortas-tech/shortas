import React from 'react';
import { ConversionStatus } from '../../services/api';

const LOOK: Record<ConversionStatus, string> = {
  Draft: '',
  Activating: ' wait',
  Active: ' good',
  Paused: ' wait',
  Archived: '',
};

const StatusBadge: React.FC<{ status: ConversionStatus }> = ({ status }) => (
  <span className={`status-label${LOOK[status]}`}>{status}</span>
);

export default StatusBadge;
