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

export const LinkIcon: React.FC<IconProps> = (props) =>
  base(
    <>
      <path d="M9.5 14.5 14.5 9.5" />
      <path d="M11 6.5 12.3 5.2a3.6 3.6 0 0 1 5.1 5.1L16 11.7" />
      <path d="M13 17.5 11.7 18.8a3.6 3.6 0 0 1-5.1-5.1L8 12.3" />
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

export const ChevronDownIcon: React.FC<IconProps> = (props) =>
  base(<path d="m6 9 6 6 6-6" />, props);
