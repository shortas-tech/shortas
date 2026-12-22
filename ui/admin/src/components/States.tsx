import React from 'react';
import { AlertCircle, LucideIcon } from 'lucide-react';

/** Why a page or list has nothing to show yet: it failed or is loading. */
export const LoadState: React.FC<{ error: string | null; loading: boolean }> = ({ error, loading }) => {
  if (error) {
    return (
      <div className="alert alert-error" role="alert">
        <AlertCircle size={16} aria-hidden="true" />
        <span>{error}</span>
      </div>
    );
  }
  if (!loading) return null;
  return (
    <div className="loading-state">
      <span className="spinner" aria-hidden="true" />
      <span>Loading…</span>
    </div>
  );
};

export const NoMatch: React.FC<{ icon: LucideIcon; text: string }> = ({ icon: Icon, text }) => (
  <div className="table-card">
    <div className="empty-state">
      <div className="empty-state-icon" aria-hidden="true">
        <Icon size={18} />
      </div>
      <p>{text}</p>
    </div>
  </div>
);

export const PlanSuspended: React.FC = () => (
  <span className="badge badge-warn">
    <span className="badge-dot" aria-hidden="true" />
    Suspended by plan
  </span>
);
