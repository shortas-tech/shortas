import React, { useEffect, useRef, useState } from 'react';
import { Link, NavLink } from 'react-router-dom';
import { CreditCard, Gauge, Globe, Layers, Link2, LogOut, Menu, ScrollText, ShieldAlert, Users, X } from 'lucide-react';
import { currentUser, signOut } from '../config/auth';
import Logo from './Logo';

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

/** As in index.css: below this the navigation is a drawer. */
const PHONE = '(max-width: 767px)';

function useIsPhone(): boolean {
  const [query] = useState(() => window.matchMedia?.(PHONE));
  const [matches, setMatches] = useState(query?.matches ?? false);
  useEffect(() => {
    const update = () => setMatches(query?.matches ?? false);
    query?.addEventListener('change', update);
    return () => query?.removeEventListener('change', update);
  }, [query]);
  return matches;
}

/** Out of reach for the keyboard, the mouse and assistive technology. React 18 has no prop for it. */
const inert = (when: boolean) => (when ? { inert: '' } : {});

const Layout: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const me = currentUser();
  const displayName = me.name ?? me.email ?? 'Administrator';
  const phone = useIsPhone();
  const [opened, setOpened] = useState(false);
  const open = phone && opened;
  const menuButton = useRef<HTMLButtonElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const close = () => setOpened(false);

  useEffect(() => {
    if (!phone) setOpened(false);
  }, [phone]);

  useEffect(() => {
    if (!open) return;
    const button = menuButton.current;
    closeButton.current?.focus();
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpened(false);
    };
    document.addEventListener('keydown', onKeyDown);
    document.body.style.overflow = 'hidden';
    return () => {
      document.removeEventListener('keydown', onKeyDown);
      document.body.style.overflow = '';
      button?.focus();
    };
  }, [open]);

  return (
    <>
      <div className="admin-bar" />
      <nav
        id="navigation"
        className={open ? 'app-sidebar is-open' : 'app-sidebar'}
        aria-label="Admin"
        {...inert(phone && !open)}
      >
        <div className="sidebar-header">
          <Link to="/" className="logo" aria-label="Shortas Admin" onClick={close}>
            <Logo />
          </Link>
          <button ref={closeButton} type="button" className="icon-btn" aria-label="Close menu" onClick={close}>
            <X size={18} aria-hidden="true" />
          </button>
        </div>
        <ul className="sidebar-nav">
          {NAV.map(({ to, label, icon: Icon, end }) => (
            <li key={to}>
              <NavLink to={to} end={end} className="sidebar-nav-item" onClick={close}>
                <Icon size={16} aria-hidden="true" />
                {label}
              </NavLink>
            </li>
          ))}
        </ul>
        <div className="sidebar-footer">
          <span className="sidebar-user-name" title={displayName}>
            {displayName}
          </span>
          {me.name && me.email && (
            <span className="sidebar-user-email" title={me.email}>
              {me.email}
            </span>
          )}
          <button type="button" className="sidebar-signout" onClick={signOut}>
            <LogOut size={14} aria-hidden="true" /> Sign out
          </button>
        </div>
      </nav>
      {open && <div className="app-backdrop" data-testid="backdrop" onClick={close} />}
      <div className="app-main" {...inert(open)}>
        <div className="app-topbar">
          <button
            ref={menuButton}
            type="button"
            className="icon-btn"
            aria-label="Open menu"
            aria-expanded={open}
            aria-controls="navigation"
            onClick={() => setOpened(true)}
          >
            <Menu size={20} aria-hidden="true" />
          </button>
          {phone && (
            <Link to="/" className="logo" aria-label="Shortas Admin">
              <Logo />
            </Link>
          )}
        </div>
        <main className="page">{children}</main>
      </div>
    </>
  );
};

export default Layout;
