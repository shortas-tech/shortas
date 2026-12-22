import React, { useEffect, useState } from 'react';
import './Header.css';
import { GithubIcon, MenuIcon, CloseIcon } from './Icons';
import BrandMark from './BrandMark';
import { getDashboardUrl } from '../config/runtimeEnv';
import { DOCS_URL, EXTERNAL, REPO_URL } from '../config/links';

const SECTIONS = [
  { href: '#conversions', label: 'Conversions' },
  { href: '#agencies', label: 'Agencies' },
  { href: '#features', label: 'Features' },
  { href: '#pricing', label: 'Pricing' },
  { href: '#faq', label: 'FAQ' },
];

const Header: React.FC = () => {
  const [isMenuOpen, setIsMenuOpen] = useState(false);
  const [isScrolled, setIsScrolled] = useState(false);

  useEffect(() => {
    const onScroll = () => {
      setIsScrolled(window.scrollY > 12);
    };
    onScroll();
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => window.removeEventListener('scroll', onScroll);
  }, []);

  return (
    <header className={`header${isScrolled ? ' header-scrolled' : ''}`}>
      <div className="container">
        <div className="nav-wrapper">
          <a href="#top" className="logo" aria-label="Shortas">
            <BrandMark size={30} />
            <span className="logo-word" aria-hidden="true">
              shortas<span className="logo-dot">.</span>
            </span>
          </a>

          <nav className={`nav ${isMenuOpen ? 'nav-open' : ''}`} aria-label="Primary">
            {SECTIONS.map((section) => (
              <a
                key={section.href}
                href={section.href}
                className="nav-link"
                onClick={() => setIsMenuOpen(false)}
              >
                {section.label}
              </a>
            ))}
            <a href={`${DOCS_URL}/`} {...EXTERNAL} className="nav-link">
              Docs
            </a>
            <a href={REPO_URL} {...EXTERNAL} className="nav-link nav-link-mobile-only">
              GitHub
            </a>
          </nav>

          <div className="header-actions">
            <a href={REPO_URL} {...EXTERNAL} className="icon-link" aria-label="View source on GitHub">
              <GithubIcon width={19} height={19} />
            </a>
            <a href={getDashboardUrl()} className="btn btn-primary header-cta">
              Start free
            </a>
            <button
              type="button"
              className="mobile-menu-toggle"
              onClick={() => setIsMenuOpen(!isMenuOpen)}
              aria-label="Toggle menu"
              aria-expanded={isMenuOpen}
            >
              {isMenuOpen ? <CloseIcon width={22} height={22} /> : <MenuIcon width={22} height={22} />}
            </button>
          </div>
        </div>
      </div>
    </header>
  );
};

export default Header;
