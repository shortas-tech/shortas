import React, { useState } from 'react';
import { Home, LogIn } from 'lucide-react';
import { login } from '../config/auth';
import PageFrame from './PageFrame';

interface LoggedOutProps {
  onLogin: () => void;
}

const LoggedOut: React.FC<LoggedOutProps> = ({ onLogin }) => {
  const [failed, setFailed] = useState(false);

  const handleKeycloakLogin = async () => {
    setFailed(false);
    try {
      await login();
    } catch (error) {
      console.error('Login failed:', error);
      setFailed(true);
    }
  };

  const handleGoToLanding = () => {
    const landingUrl = import.meta.env.REACT_APP_LANDING_URL || 'https://shortas.com';
    window.location.href = landingUrl;
  };

  return (
    <PageFrame title="You're Logged Out" subtitle="Sign in to access your dashboard">
      <p>
        You have been logged out of your account.
        Sign in again to access your dashboard or visit our landing page.
      </p>
      {failed && (
        <div className="alert alert-error" role="alert">
          We can't sign you in right now. Please try again in a few minutes.
        </div>
      )}
      <div className="frame-actions">
        <button type="button" className="btn btn-primary" onClick={handleKeycloakLogin}>
          <LogIn size={16} aria-hidden="true" />
          Sign In to Dashboard
        </button>
        <button type="button" className="btn btn-outline" onClick={handleGoToLanding}>
          <Home size={16} aria-hidden="true" />
          Visit Landing Page
        </button>
      </div>
      <p className="field-hint">
        Powered by <strong>Keycloak</strong> for secure authentication
      </p>
    </PageFrame>
  );
};

export default LoggedOut;
