import React from 'react';
import { NavLink } from 'react-router-dom';
import { Gauge, Link2, LogOut, ScrollText, Users } from 'lucide-react';
import { currentUser, signOut } from '../config/keycloak';

const NAV = [
  { to: '/', label: 'Overview', icon: Gauge, end: true },
  { to: '/users', label: 'Users', icon: Users },
  { to: '/routes', label: 'Routes', icon: Link2 },
  { to: '/audit', label: 'Audit', icon: ScrollText },
];

const Layout: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const me = currentUser();
  return (
    <div className="shell">
      <nav className="sidebar" aria-label="Admin">
        <div className="brand">Shortas Admin</div>
        <ul>
          {NAV.map(({ to, label, icon: Icon, end }) => (
            <li key={to}>
              <NavLink to={to} end={end}>
                <Icon size={16} aria-hidden="true" /> {label}
              </NavLink>
            </li>
          ))}
        </ul>
        <div className="sidebar-footer">
          <span className="muted">{me.email ?? me.name}</span>
          <button type="button" className="btn btn-link" onClick={signOut}>
            <LogOut size={14} aria-hidden="true" /> Sign out
          </button>
        </div>
      </nav>
      <main className="content">{children}</main>
    </div>
  );
};

export default Layout;
