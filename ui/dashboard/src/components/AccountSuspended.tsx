import React from 'react';
import { LogOut, Mail } from 'lucide-react';
import keycloak from '../config/keycloak';
import Logo from './Logo';
import './LoggedOut.css';

/** Where a suspended user writes to have the block reviewed. */
export const SUPPORT_EMAIL = process.env.REACT_APP_SUPPORT_EMAIL || 'support@shortas.com';

/**
 * Shown instead of the dashboard when a system administrator blocked the
 * account: the API refuses everything else, and the user's links do not
 * redirect. Loads no workspace data.
 */
const AccountSuspended: React.FC = () => (
  <div className="auth-page" data-testid="account-suspended">
    <div className="auth-card">
      <div className="auth-card-body">
        <div className="auth-header">
          <Logo size={32} />
          <h2>Your account is suspended</h2>
          <p>An administrator suspended this account.</p>
        </div>

        <p className="auth-description">
          While it is suspended you cannot use the dashboard, the API or AI assistants, and your links do not
          redirect. If you think this is a mistake, contact support to have it reviewed.
        </p>

        <div className="auth-actions">
          <a className="btn btn-primary btn-block" href={`mailto:${SUPPORT_EMAIL}?subject=Account%20suspended`}>
            <Mail size={16} />
            Contact support
          </a>
          <button type="button" className="btn btn-outline btn-block" onClick={() => keycloak.logout()}>
            <LogOut size={16} />
            Sign out
          </button>
        </div>
      </div>
    </div>
  </div>
);

export default AccountSuspended;
