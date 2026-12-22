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
  gap: 0.875rem;
  padding: 0.875rem 1rem;
  border: 1px solid var(--border-primary);
  border-radius: var(--radius-lg);
  background: var(--bg-primary);
  color: var(--text-primary);
  text-decoration: none;
  transition: border-color var(--transition-fast), background var(--transition-fast), box-shadow var(--transition-fast), transform var(--transition-fast);
}
.sec-link:hover {
  border-color: var(--color-primary);
  background: var(--bg-elevated);
  box-shadow: var(--shadow-sm), 0 0 0 3px var(--color-primary-alpha);
  transform: translateY(-1px);
}
.sec-link-icon {
  width: 40px;
  height: 40px;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--color-primary-light);
  border-radius: var(--radius-lg);
  color: var(--color-primary);
  flex-shrink: 0;
  transition: transform var(--transition-fast);
}
.sec-link:hover .sec-link-icon {
  transform: scale(1.06);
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
  transition: transform var(--transition-fast), color var(--transition-fast);
}
.sec-link:hover .sec-link-arrow {
  color: var(--color-primary);
  transform: translate(2px, -2px);
}
.theme-preview {
  width: 72px;
  height: 44px;
  border-radius: var(--radius-md);
  border: 1px solid rgba(148, 163, 184, 0.35);
  overflow: hidden;
  display: flex;
  margin-bottom: 0.25rem;
}
.theme-preview-light {
  background: #f5f7fa;
}
.theme-preview-light .theme-preview-nav {
  width: 18px;
  background: #ffffff;
  border-right: 1px solid #e2e8f0;
}
.theme-preview-light .theme-preview-body {
  flex: 1;
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.theme-preview-light .theme-preview-bar {
  height: 6px;
  border-radius: 3px;
  background: #3b82f6;
  width: 60%;
}
.theme-preview-light .theme-preview-card {
  flex: 1;
  border-radius: 3px;
  background: #ffffff;
  border: 1px solid #e2e8f0;
}
.theme-preview-dark {
  background: #0b0e14;
}
.theme-preview-dark .theme-preview-nav {
  width: 18px;
  background: #11151f;
  border-right: 1px solid #21293a;
}
.theme-preview-dark .theme-preview-body {
  flex: 1;
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.theme-preview-dark .theme-preview-bar {
  height: 6px;
  border-radius: 3px;
  background: #60a5fa;
  width: 60%;
}
.theme-preview-dark .theme-preview-card {
  flex: 1;
  border-radius: 3px;
  background: #141926;
  border: 1px solid #21293a;
}
.theme-option-label {
  display: inline-flex;
  align-items: center;
  gap: 0.35rem;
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
                      type="button"
                      className={`theme-option ${theme === 'light' ? 'active' : ''}`}
                      onClick={() => setTheme('light')}
                    >
                      <span className="theme-preview theme-preview-light" aria-hidden="true">
                        <span className="theme-preview-nav" />
                        <span className="theme-preview-body">
                          <span className="theme-preview-bar" />
                          <span className="theme-preview-card" />
                        </span>
                      </span>
                      <span className="theme-option-label">
                        <Sun size={15} />
                        <span>Light</span>
                      </span>
                    </button>
                    <button
                      type="button"
                      className={`theme-option ${theme === 'dark' ? 'active' : ''}`}
                      onClick={() => setTheme('dark')}
                    >
                      <span className="theme-preview theme-preview-dark" aria-hidden="true">
                        <span className="theme-preview-nav" />
                        <span className="theme-preview-body">
                          <span className="theme-preview-bar" />
                          <span className="theme-preview-card" />
                        </span>
                      </span>
                      <span className="theme-option-label">
                        <Moon size={15} />
                        <span>Dark</span>
                      </span>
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
