import React, { useEffect } from 'react';
import { ExternalLink, Moon, Sun } from 'lucide-react';
import { useTheme } from '../contexts/ThemeContext';
import LedgerSection from './LedgerSection';
import PlanCard from './plans/PlanCard';
import './DesignSystem.css';
import { getAccountUrl } from '../config/runtimeEnv';
import './Settings.css';

const THEMES = [
  { value: 'light', label: 'Light', Icon: Sun },
  { value: 'dark', label: 'Dark', Icon: Moon },
] as const;

const Settings: React.FC = () => {
  const { theme, setTheme } = useTheme();
  const accountUrl = getAccountUrl();

  // Upgrade hints link to /settings#plan.
  useEffect(() => {
    if (window.location.hash === '#plan') document.getElementById('plan')?.scrollIntoView?.();
  }, []);

  return (
    <div className="container">
      <div className="page-narrow">
        <div className="page-header">
          <div className="page-title-section">
            <h1 className="page-title">Settings</h1>
            <p className="page-subtitle">Manage your plan, appearance and account security</p>
          </div>
        </div>

        <PlanCard />

        <LedgerSection title="Appearance" summary="Customize your dashboard appearance">
          <div className="theme-options" role="group" aria-label="Theme">
            {THEMES.map(({ value, label, Icon }) => (
              <button
                key={value}
                type="button"
                className={`option-btn theme-option${theme === value ? ' active' : ''}`}
                aria-pressed={theme === value}
                onClick={() => setTheme(value)}
              >
                <span className={`theme-preview ${value}`} aria-hidden="true" />
                <span className="theme-option-label">
                  <Icon size={15} aria-hidden="true" />
                  <span>{label}</span>
                </span>
              </button>
            ))}
          </div>
          <p className="ledger-detail">
            Current theme: <strong>{theme === 'light' ? 'Light' : 'Dark'}</strong>
          </p>
        </LedgerSection>

        <LedgerSection title="Security" summary="Manage your password and two-factor authentication">
          {accountUrl ? (
            <a
              // The account console (keycloak.v3) routes by path; its "Signing in"
              // page holds both the password and the authenticator app.
              href={`${accountUrl}/account-security/signing-in`}
              target="_blank"
              rel="noopener noreferrer"
              className="ledger-row account-link"
            >
              <span className="ledger-row-main">
                <span className="ledger-name">Change Password</span>
                <span className="ledger-detail">Change your password or set up two-factor authentication</span>
              </span>
              <ExternalLink size={14} aria-hidden="true" />
            </a>
          ) : (
            // Cognito has no account console: the password is reset from the sign-in page.
            <div className="ledger-row account-link" data-testid="password-reset-guidance">
              <span className="ledger-row-main">
                <span className="ledger-name">Change Password</span>
                <span className="ledger-detail">
                  Sign out, then choose <strong>Forgot password</strong> on the sign-in page to set a new one.
                </span>
              </span>
            </div>
          )}
        </LedgerSection>
      </div>
    </div>
  );
};

export default Settings;
