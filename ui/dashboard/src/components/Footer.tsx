import React from 'react';
import { getPolicyLinks } from '../config/runtimeEnv';
import './Footer.css';

const Footer: React.FC = () => {
  const currentYear = new Date().getFullYear();
  const { terms, privacy } = getPolicyLinks();

  return (
    <footer className="app-footer">
      <span>&copy; {currentYear} Shortas</span>
      {terms && privacy && (
        <div className="footer-links">
          <a href={terms} target="_blank" rel="noopener noreferrer">Terms</a>
          <a href={privacy} target="_blank" rel="noopener noreferrer">Privacy</a>
        </div>
      )}
    </footer>
  );
};

export default Footer;
