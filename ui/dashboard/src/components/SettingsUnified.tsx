import React, { useEffect } from 'react';
import {
  Sun,
  Moon,
  Monitor,
  Shield,
  KeyRound,
  ExternalLink,
} from 'lucide-react';
import { useTheme } from '../contexts/ThemeContext';
import PlanCard from './plans/PlanCard';
import './DesignSystem.css';
import { getAccountUrl } from '../config/runtimeEnv';


const securityStyles = `
.sec-links {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}
.sec-link {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.75rem 1rem;
  border: 1px solid var(--border-primary);
  border-radius: var(--radius-md);
  background: var(--bg-primary);
  color: var(--text-primary);
  text-decoration: none;
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast);
}
.sec-link:hover {
  border-color: var(--color-primary);
  box-shadow: 0 0 0 3px var(--color-primary-light);
}
.sec-link-icon {
  width: 36px;
  height: 36px;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--bg-tertiary);
  border-radius: var(--radius-sm);
  color: var(--text-secondary);
  flex-shrink: 0;
}
.sec-link-text {
  flex: 1;
  min-width: 0;
}
.sec-link-title {
  font-size: 0.875rem;
  font-weight: 600;
}
.sec-link-desc {
  font-size: 0.75rem;
  color: var(--text-muted);
  margin-top: 0.125rem;
}
.sec-link-arrow {
  color: var(--text-muted);
  flex-shrink: 0;
}
`;

const Settings: React.FC = () => {
  const { theme, setTheme } = useTheme();
  const accountUrl = getAccountUrl();

  // Upgrade hints link to /settings#plan.
  useEffect(() => {
    if (window.location.hash === '#plan') document.getElementById('plan')?.scrollIntoView?.();
  }, []);

  return (
    <>
      <style>{securityStyles}</style>
      <div className="container">
        <div className="page-narrow">
          <div className="page-header">
            <div className="page-title-section">
              <h1 className="page-title">Settings</h1>
              <p className="page-subtitle">Manage your plan, appearance and account security</p>
            </div>
          </div>

          <PlanCard />

          {/* Appearance */}
          <div className="card" style={{ marginBottom: '1.5rem' }}>
            <div className="card-header">
              <h3 className="card-title">
                <Monitor size={20} />
                Appearance
              </h3>
              <p className="card-subtitle">Customize your dashboard appearance</p>
            </div>
            <div className="card-body">
              <div className="form-group">
                <label className="form-label">Theme</label>
                <div className="theme-selector">
                  <div className="theme-options">
                    <button
                      className={`theme-option ${theme === 'light' ? 'active' : ''}`}
                      onClick={() => setTheme('light')}
                    >
                      <Sun size={20} />
                      <span>Light</span>
                    </button>
                    <button
                      className={`theme-option ${theme === 'dark' ? 'active' : ''}`}
                      onClick={() => setTheme('dark')}
                    >
                      <Moon size={20} />
                      <span>Dark</span>
                    </button>
                  </div>
                  <p className="text-sm text-muted">
                    Current theme: <strong>{theme === 'light' ? 'Light' : 'Dark'}</strong>
                  </p>
                </div>
              </div>
            </div>
          </div>

          {/* Security */}
          <div className="card">
            <div className="card-header">
              <h3 className="card-title">
                <Shield size={20} />
                Security
              </h3>
              <p className="card-subtitle">Manage your password and two-factor authentication</p>
            </div>
            <div className="card-body">
              {accountUrl ? (
                <div className="sec-links">
                  <a
                    // The account console (keycloak.v3) routes by path; its "Signing in"
                    // page holds both the password and the authenticator app.
                    href={`${accountUrl}/account-security/signing-in`}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="sec-link"
                  >
                    <div className="sec-link-icon">
                      <KeyRound size={18} />
                    </div>
                    <div className="sec-link-text">
                      <div className="sec-link-title">Change Password</div>
                      <div className="sec-link-desc">Change your password or set up two-factor authentication</div>
                    </div>
                    <ExternalLink size={14} className="sec-link-arrow" />
                  </a>
                </div>
              ) : (
                // Cognito has no account console: the password is reset from the sign-in page.
                <div className="sec-links" data-testid="password-reset-guidance">
                  <div className="sec-link">
                    <div className="sec-link-icon">
                      <KeyRound size={18} />
                    </div>
                    <div className="sec-link-text">
                      <div className="sec-link-title">Change Password</div>
                      <div className="sec-link-desc">
                        Sign out, then choose <strong>Forgot password</strong> on the sign-in page to set a new one.
                      </div>
                    </div>
                  </div>
                </div>
              )}
            </div>
          </div>
        </div>
      </div>
    </>
  );
};

export default Settings;
