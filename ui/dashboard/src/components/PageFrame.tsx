import React from 'react';
import Logo from './Logo';
import './PageFrame.css';

/** The layout of pages outside the app shell: the logo, a rule, one column. */
const PageFrame: React.FC<{ title?: React.ReactNode; subtitle?: React.ReactNode; testId?: string; children: React.ReactNode }> = ({
  title,
  subtitle,
  testId,
  children,
}) => (
  <main className="frame" data-testid={testId}>
    <div className="frame-logo">
      <Logo size={28} />
      <span>shortas<span className="frame-logo-dot">.</span></span>
    </div>
    <div className="frame-body">
      {title && <h1 className="page-title">{title}</h1>}
      {subtitle && <p className="page-subtitle">{subtitle}</p>}
      {children}
    </div>
  </main>
);

export default PageFrame;
