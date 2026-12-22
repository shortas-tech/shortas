import React from 'react';
import { Link, NavLink } from 'react-router-dom';
import { CreditCard, Gauge, Globe, Layers, Link2, LogOut, ScrollText, ShieldAlert, Users } from 'lucide-react';
import { currentUser, signOut } from '../config/keycloak';

const NAV = [
  { to: '/', label: 'Overview', icon: Gauge, end: true },
  { to: '/review', label: 'Review', icon: ShieldAlert },
  { to: '/users', label: 'Users', icon: Users },
  { to: '/workspaces', label: 'Workspaces', icon: Layers },
  { to: '/domains', label: 'Domains', icon: Globe },
  { to: '/plans', label: 'Plans', icon: CreditCard },
  { to: '/routes', label: 'Routes', icon: Link2 },
  { to: '/audit', label: 'Audit', icon: ScrollText },
];

export const BrandMark: React.FC<{ className?: string }> = ({ className = 'brand-mark' }) => (
  <svg className={className} viewBox="0 0 32 32" aria-hidden="true">
    <rect width="32" height="32" rx="7" fill="#1e293b" />
    <path
      d="M18.5 13.2c-.8-1.2-2.1-1.8-3.6-1.8-2 0-3.5 1-3.5 2.6 0 3.6 7.3 2 7.3 5.9 0 1.7-1.6 2.8-3.8 2.8-1.7 0-3.1-.7-3.8-1.9"
      fill="none"
      stroke="#ffffff"
      strokeWidth="3"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
    <circle cx="23" cy="21.5" r="2.6" fill="#f59e0b" />
  </svg>
);

export function initials(name?: string | null, email?: string | null): string {
  const source = (name || email || 'A').trim();
  const parts = source.split(/[\s@._-]+/).filter(Boolean);
  if (parts.length >= 2) return (parts[0][0] + parts[1][0]).toUpperCase();
  return source.slice(0, 2).toUpperCase();
}

const Layout: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const me = currentUser();
  const displayName = me.name ?? me.email ?? 'Administrator';

  return (
    <div className="shell">
      <nav className="sidebar" aria-label="Admin">
        <Link to="/" className="brand">
          <BrandMark />
          <span className="brand-text">
            Shortas <span className="brand-tag">Admin</span>
          </span>
        </Link>

        <div className="nav-section">
          <div className="nav-heading">Console</div>
          <ul>
            {NAV.map(({ to, label, icon: Icon, end }) => (
              <li key={to}>
                <NavLink to={to} end={end}>
                  <Icon size={17} aria-hidden="true" />
                  <span>{label}</span>
                </NavLink>
              </li>
            ))}
          </ul>
        </div>

        <div className="sidebar-footer">
          <div className="sidebar-user">
            <span className="avatar" aria-hidden="true">
              {initials(me.name, me.email)}
            </span>
            <div className="sidebar-user-meta">
              <span className="sidebar-user-name" title={displayName}>
                {displayName}
              </span>
              {me.name && me.email && (
                <span className="sidebar-user-email" title={me.email}>
                  {me.email}
                </span>
              )}
            </div>
          </div>
          <button type="button" className="btn sidebar-signout" onClick={signOut}>
            <LogOut size={15} aria-hidden="true" /> Sign out
          </button>
        </div>
      </nav>
      <main className="content">
        <div className="content-inner">{children}</div>
      </main>
    </div>
  );
};

export default Layout;
