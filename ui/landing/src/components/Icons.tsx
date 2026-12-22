import React from 'react';

type IconProps = React.SVGProps<SVGSVGElement>;

const base = (children: React.ReactNode, props: IconProps) => (
  <svg
    width="24"
    height="24"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.75"
    strokeLinecap="round"
    strokeLinejoin="round"
    {...props}
  >
    {children}
  </svg>
);

export const BarChartIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <path d="M3 21h18" />
      <rect x="5" y="14" width="3.2" height="4" rx="0.5" />
      <rect x="10.4" y="8" width="3.2" height="10" rx="0.5" />
      <rect x="15.8" y="11" width="3.2" height="7" rx="0.5" />
    </>,
    props
  );

export const LinkIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <path d="M9.5 14.5 14.5 9.5" />
      <path d="M11 6.5 12.3 5.2a3.6 3.6 0 0 1 5.1 5.1L16 11.7" />
      <path d="M13 17.5 11.7 18.8a3.6 3.6 0 0 1-5.1-5.1L8 12.3" />
    </>,
    props
  );

export const ShieldIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <path d="M12 3 4.5 5.8V11c0 5 3.3 7.8 7.5 10 4.2-2.2 7.5-5 7.5-10V5.8L12 3z" />
      <path d="M9 12.2 11.3 14.5 15.3 10" />
    </>,
    props
  );

export const GlobeIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M3 12h18" />
      <path d="M12 3c2.5 2.5 3.8 5.7 3.8 9s-1.3 6.5-3.8 9c-2.5-2.5-3.8-5.7-3.8-9s1.3-6.5 3.8-9z" />
    </>,
    props
  );

export const GithubIcon: React.FC<IconProps> = (props) =>
  base(
    <path d="M12 2a10 10 0 0 0-3.16 19.5c.5.1.68-.22.68-.48v-1.7c-2.78.6-3.37-1.34-3.37-1.34-.46-1.15-1.11-1.46-1.11-1.46-.9-.62.07-.6.07-.6 1 .07 1.53 1.03 1.53 1.03.9 1.52 2.34 1.08 2.91.83.09-.65.35-1.08.63-1.33-2.22-.25-4.56-1.11-4.56-4.95 0-1.09.39-1.98 1.03-2.68-.1-.26-.45-1.3.1-2.7 0 0 .84-.27 2.75 1.02a9.6 9.6 0 0 1 5 0c1.91-1.3 2.75-1.02 2.75-1.02.55 1.4.2 2.44.1 2.7.64.7 1.03 1.59 1.03 2.68 0 3.85-2.35 4.7-4.58 4.94.36.31.68.92.68 1.85v2.75c0 .26.18.57.69.48A10 10 0 0 0 12 2z" />,
    props
  );

export const MenuIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <path d="M3 6h18" />
      <path d="M3 12h18" />
      <path d="M3 18h18" />
    </>,
    props
  );

export const CloseIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <path d="M18 6 6 18" />
      <path d="M6 6 18 18" />
    </>,
    props
  );

export const ArrowRightIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <path d="M5 12h14" />
      <path d="m13 6 6 6-6 6" />
    </>,
    props
  );

export const UsersIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <circle cx="9" cy="8" r="3" />
      <path d="M3.5 20c0-3.3 2.5-6 5.5-6s5.5 2.7 5.5 6" />
      <path d="M16 8.2a3 3 0 1 1 1.3 5.6" />
      <path d="M15.3 14c2.6.3 4.7 2.8 4.7 6" />
    </>,
    props
  );

export const CheckIcon: React.FC<IconProps> = (props) =>
  base(<path d="m5 12 5 5 9-10" />, props);

export const MinusIcon: React.FC<IconProps> = (props) =>
  base(<path d="M6 12h12" />, props);

export const QrCodeIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <rect x="3.5" y="3.5" width="6.5" height="6.5" rx="1" />
      <rect x="14" y="3.5" width="6.5" height="6.5" rx="1" />
      <rect x="3.5" y="14" width="6.5" height="6.5" rx="1" />
      <path d="M14 14h2.5v2.5" />
      <path d="M20.5 14v.01" />
      <path d="M14 20.5h2.5" />
      <path d="M20.5 17.5v3" />
    </>,
    props
  );

export const FolderIcon: React.FC<IconProps> = (props) =>
  base(
    <path d="M3.5 18V6.5A1.5 1.5 0 0 1 5 5h4l2 2.5h8A1.5 1.5 0 0 1 20.5 9v9a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 18z" />,
    props
  );

export const SparklesIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <path d="M12 3l1.8 4.8L18.6 9.6l-4.8 1.8L12 16.2l-1.8-4.8-4.8-1.8 4.8-1.8L12 3z" />
      <path d="M19 15l.8 2 2 .8-2 .8-.8 2-.8-2-2-.8 2-.8.8-2z" />
    </>,
    props
  );

export const LockIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <rect x="5" y="11" width="14" height="9.5" rx="2" />
      <path d="M8 11V7.5a4 4 0 0 1 8 0V11" />
    </>,
    props
  );

export const ChevronDownIcon: React.FC<IconProps> = (props) =>
  base(<path d="m6 9 6 6 6-6" />, props);

export const TrendingUpIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <path d="M3.5 17.5 9.5 11.5l4 4 7-7" />
      <path d="M15.5 8.5h5v5" />
    </>,
    props
  );

export const GitBranchIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <circle cx="6" cy="6" r="2.5" />
      <circle cx="18" cy="6" r="2.5" />
      <circle cx="6" cy="18" r="2.5" />
      <path d="M6 8.5v7" />
      <path d="M18 8.5c0 4.5-3.5 6-12 6" />
    </>,
    props
  );

export const ActivityIcon: React.FC<IconProps> = (props) =>
  base(
    <path d="M21 12h-3.5l-2.5 7-4-14-2.5 7H3" />,
    props
  );

export const SlidersIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <path d="M4 7h16" />
      <path d="M4 17h16" />
      <circle cx="9" cy="7" r="2.25" fill="var(--color-bg, #ffffff)" />
      <circle cx="15" cy="17" r="2.25" fill="var(--color-bg, #ffffff)" />
    </>,
    props
  );
