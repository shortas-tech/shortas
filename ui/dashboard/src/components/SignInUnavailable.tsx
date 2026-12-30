import React from 'react';
import { Mail, RefreshCw } from 'lucide-react';
import { isDevelopment } from '../config/development';
import { SUPPORT_EMAIL } from './AccountSuspended';
import PageFrame from './PageFrame';

interface SignInUnavailableProps {
  /** The technical reason, shown to developers only. */
  error?: string;
  onRetry: () => void;
}

/** Shown when the sign-in service cannot be reached. */
const SignInUnavailable: React.FC<SignInUnavailableProps> = ({ error, onRetry }) => (
  <PageFrame title="Sign-in is unavailable" testId="sign-in-unavailable">
    <p role="alert">
      We can't sign you in right now. Please try again in a few minutes. If it keeps happening, contact support.
    </p>
    <div className="frame-actions">
      <button type="button" className="btn btn-primary" onClick={onRetry}>
        <RefreshCw size={16} aria-hidden="true" />
        Try again
      </button>
      <a className="btn btn-outline" href={`mailto:${SUPPORT_EMAIL}?subject=Cannot%20sign%20in`}>
        <Mail size={16} aria-hidden="true" />
        Contact support
      </a>
    </div>
    {isDevelopment && (
      <p className="field-hint">
        Development only: {error} Run <code>./test-keycloak.sh</code> to check Keycloak, or set{' '}
        <code>REACT_APP_USE_MOCK_DATA=true</code> in <code>.env.local</code> to work without it.
      </p>
    )}
  </PageFrame>
);

export default SignInUnavailable;
