import React from 'react';
import { LogOut, Mail } from 'lucide-react';
import { logout } from '../config/auth';
import PageFrame from './PageFrame';

/** Where a suspended user writes to have the block reviewed. */
export const SUPPORT_EMAIL = import.meta.env.REACT_APP_SUPPORT_EMAIL || 'support@shortas.com';

/**
 * Shown instead of the dashboard when a system administrator blocked the
 * account: the API refuses everything else, and the user's links do not
 * redirect. Loads no workspace data.
 */
const AccountSuspended: React.FC = () => (
  <PageFrame title="Your account is suspended" subtitle="An administrator suspended this account." testId="account-suspended">
    <p>
      While it is suspended you cannot use the dashboard, the API or AI assistants, and your links do not
      redirect. If you think this is a mistake, contact support to have it reviewed.
    </p>
    <div className="frame-actions">
      <a className="btn btn-primary" href={`mailto:${SUPPORT_EMAIL}?subject=Account%20suspended`}>
        <Mail size={16} aria-hidden="true" />
        Contact support
      </a>
      <button type="button" className="btn btn-outline" onClick={() => logout()}>
        <LogOut size={16} aria-hidden="true" />
        Sign out
      </button>
    </div>
  </PageFrame>
);

export default AccountSuspended;
