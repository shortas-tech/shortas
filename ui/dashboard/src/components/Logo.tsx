import React from 'react';

interface LogoProps {
  size?: number;
  className?: string;
}

/**
 * The Shortas mark: a white "s" and an amber dot on a navy tile, in fixed
 * brand colours. Geometry copied from ui/brand/shortas-icon.svg, the source of
 * truth: change both together. The faint inner ring (not in the icon files)
 * keeps the tile's edge visible in the dark theme and disappears on white.
 */
const Logo: React.FC<LogoProps> = ({ size = 24, className = '' }) => {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      className={className}
      aria-hidden="true"
      focusable="false"
    >
      <rect width="32" height="32" rx="7" fill="#0f172a" />
      <rect x="0.5" y="0.5" width="31" height="31" rx="6.5" fill="none" stroke="#ffffff" strokeOpacity="0.14" />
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
};

export default Logo;
