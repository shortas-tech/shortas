import React from 'react';

/** The Shortas mark. Geometry from ui/brand/shortas-icon.svg: change both together. */
export const BrandMark: React.FC = () => (
  <svg width={26} height={26} viewBox="0 0 32 32" aria-hidden="true" focusable="false">
    <rect width="32" height="32" rx="7" fill="#0f172a" />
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

/** The mark, the wordmark and the label that says this is not the customer dashboard. */
const Logo: React.FC = () => (
  <>
    <BrandMark />
    <span className="logo-text">
      shortas<span className="logo-dot">.</span>
    </span>
    <span className="logo-label">Admin</span>
  </>
);

export default Logo;
