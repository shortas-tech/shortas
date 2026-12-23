import React from 'react';
import Notice from './Notice';
import StatusLabel from './StatusLabel';

export const Loading: React.FC<{ text?: string }> = ({ text = 'Loading…' }) => (
  <div className="loading-state">
    <span className="spinner" aria-hidden="true" />
    <span>{text}</span>
  </div>
);

/** Why a page or list has nothing to show yet: it failed or is loading. */
export const LoadState: React.FC<{ error: string | null; loading: boolean }> = ({ error, loading }) => {
  if (error) {
    return (
      <Notice tone="bad" role="alert">
        {error}
      </Notice>
    );
  }
  return loading ? <Loading /> : null;
};

export const NoMatch: React.FC<{ text: string }> = ({ text }) => <p className="no-match">{text}</p>;

export const PlanSuspended: React.FC = () => <StatusLabel tone="wait">Suspended by plan</StatusLabel>;
