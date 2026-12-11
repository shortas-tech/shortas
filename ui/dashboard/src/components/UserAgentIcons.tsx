import React from 'react';
import { Bot, Globe, HelpCircle, LucideIcon, Monitor, Smartphone, Tablet } from 'lucide-react';
import { DeviceType } from '../utils/deviceType';

// Simplified, single-colour marks for the browsers and operating systems the
// click stream sees most. They are drawn in currentColor on lucide's 24px grid
// and stroke width, so they follow the theme and sit beside lucide icons. They
// only name the product printed next to them, so they are hidden from screen
// readers.

export interface UserAgentIconProps {
  size?: number;
  className?: string;
}

export type UserAgentIcon = React.FC<UserAgentIconProps>;

const mark = (name: string, body: React.ReactNode, filled = false): UserAgentIcon => {
  const Icon: UserAgentIcon = ({ size = 14, className }) => (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill={filled ? 'currentColor' : 'none'}
      stroke={filled ? 'none' : 'currentColor'}
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
      data-icon={name}
      className={className}
    >
      {body}
    </svg>
  );
  Icon.displayName = `UserAgentIcon(${name})`;
  return Icon;
};

const fromLucide = (name: string, Lucide: LucideIcon): UserAgentIcon => {
  const Icon: UserAgentIcon = ({ size = 14, className }) => (
    <Lucide size={size} className={className} aria-hidden="true" focusable="false" data-icon={name} />
  );
  Icon.displayName = `UserAgentIcon(${name})`;
  return Icon;
};

const chromeBody = (
  <>
    <circle cx="12" cy="12" r="10" />
    <circle cx="12" cy="12" r="4" />
    <line x1="21.17" y1="8" x2="12" y2="8" />
    <line x1="3.95" y1="6.06" x2="8.54" y2="14" />
    <line x1="10.88" y1="21.94" x2="15.46" y2="14" />
  </>
);

export const ChromeIcon = mark('chrome', chromeBody);
export const ChromeOsIcon = mark('chrome-os', chromeBody);

export const SafariIcon = mark(
  'safari',
  <>
    <circle cx="12" cy="12" r="10" />
    <polygon points="16.24 7.76 14.12 14.12 7.76 16.24 9.88 9.88" />
  </>
);

export const FirefoxIcon = mark(
  'firefox',
  <>
    <circle cx="12" cy="12" r="10" />
    <path d="M7.5 4.5C6 7 6.5 9.5 8.5 10.5c1-2 3.5-2.5 5.5-1.5 2.5 1.5 2.5 5 .5 6.5-2 1.5-5 1-6.5-.5" />
  </>
);

export const EdgeIcon = mark(
  'edge',
  <>
    <path d="M21.5 12.5A9.5 9.5 0 1 1 12 2.5c5 0 9.5 3.5 9.5 8 0 2.5-2 4-4.5 4-2 0-3-1-3-1" />
    <path d="M12 2.5c-3.5 0-6 3-6 6.5 0 4.5 3.5 7.5 8 7.5 2.5 0 4.5-1 6-2.5" />
  </>
);

export const OperaIcon = mark(
  'opera',
  <>
    <circle cx="12" cy="12" r="10" />
    <ellipse cx="12" cy="12" rx="4" ry="7" />
  </>
);

export const SamsungInternetIcon = mark(
  'samsung-internet',
  <>
    <circle cx="12" cy="12" r="6.5" />
    <path d="M4.5 17.5C2 20 1.5 21.5 3 22c2.5.5 9-3 13.5-7.5S23.5 4 22 2.5c-.5-.5-2 0-4 1.5" />
  </>
);

export const AppleIcon = mark(
  'apple',
  <path d="M16.4 12.6c0-2.3 1.9-3.4 2-3.5-1.1-1.6-2.8-1.8-3.4-1.8-1.4-.1-2.8.9-3.5.9s-1.9-.9-3.1-.8c-1.6 0-3 .9-3.8 2.3-1.6 2.8-.4 7 1.2 9.3.8 1.1 1.7 2.4 2.9 2.3 1.2 0 1.6-.7 3-.7s1.8.7 3.1.7c1.3 0 2.1-1.1 2.8-2.3.9-1.3 1.3-2.6 1.3-2.6s-2.5-1-2.5-3.8zM14.2 5.8c.6-.8 1.1-1.9 1-3-.9 0-2.1.6-2.7 1.4-.6.7-1.1 1.8-1 2.9 1 .1 2.1-.5 2.7-1.3z" />,
  true
);

export const WindowsIcon = mark(
  'windows',
  <>
    <rect x="3" y="3" width="8.25" height="8.25" rx="0.5" />
    <rect x="12.75" y="3" width="8.25" height="8.25" rx="0.5" />
    <rect x="3" y="12.75" width="8.25" height="8.25" rx="0.5" />
    <rect x="12.75" y="12.75" width="8.25" height="8.25" rx="0.5" />
  </>,
  true
);

export const AndroidIcon = mark(
  'android',
  <>
    <path d="M4 18a8 8 0 0 1 16 0z" />
    <line x1="7" y1="10.5" x2="5" y2="7" />
    <line x1="17" y1="10.5" x2="19" y2="7" />
    <circle cx="9" cy="14.5" r="0.5" />
    <circle cx="15" cy="14.5" r="0.5" />
  </>
);

export const LinuxIcon = mark(
  'linux',
  <>
    <path d="M12 2.5a3.5 3.5 0 0 0-3.5 3.5v3c0 1.5-3.5 4.5-3.5 8 0 2.5 2.5 4.5 7 4.5s7-2 7-4.5c0-3.5-3.5-6.5-3.5-8V6A3.5 3.5 0 0 0 12 2.5z" />
    <path d="M10.5 9.5l1.5 1 1.5-1" />
    <circle cx="10.5" cy="6.5" r="0.5" />
    <circle cx="13.5" cy="6.5" r="0.5" />
  </>
);

export const GenericBrowserIcon = fromLucide('generic-browser', Globe);
export const GenericOsIcon = fromLucide('generic-os', Monitor);

const BROWSER_ICONS: Record<string, UserAgentIcon> = {
  chrome: ChromeIcon,
  'chrome mobile': ChromeIcon,
  'chrome mobile ios': ChromeIcon,
  'chrome mobile webview': ChromeIcon,
  chromium: ChromeIcon,
  'headlesschrome': ChromeIcon,
  safari: SafariIcon,
  'mobile safari': SafariIcon,
  'mobile safari ui/wkwebview': SafariIcon,
  firefox: FirefoxIcon,
  'firefox mobile': FirefoxIcon,
  'firefox ios': FirefoxIcon,
  edge: EdgeIcon,
  'edge mobile': EdgeIcon,
  opera: OperaIcon,
  'opera mobile': OperaIcon,
  'opera mini': OperaIcon,
  'samsung internet': SamsungInternetIcon,
};

const OS_ICONS: Record<string, UserAgentIcon> = {
  'mac os x': AppleIcon,
  macos: AppleIcon,
  ios: AppleIcon,
  ipados: AppleIcon,
  windows: WindowsIcon,
  android: AndroidIcon,
  linux: LinuxIcon,
  ubuntu: LinuxIcon,
  fedora: LinuxIcon,
  'chrome os': ChromeOsIcon,
};

const key = (family?: string | null) => (family ?? '').trim().toLowerCase();

/** The icon for a browser family as the user-agent parser names it. */
export const browserIcon = (family?: string | null): UserAgentIcon => BROWSER_ICONS[key(family)] ?? GenericBrowserIcon;

/** The icon for an operating system family as the user-agent parser names it. */
export const osIcon = (family?: string | null): UserAgentIcon => OS_ICONS[key(family)] ?? GenericOsIcon;

const DEVICE_TYPE_ICONS: Record<DeviceType, UserAgentIcon> = {
  desktop: fromLucide('desktop', Monitor),
  mobile: fromLucide('mobile', Smartphone),
  tablet: fromLucide('tablet', Tablet),
  bot: fromLucide('bot', Bot),
  unknown: fromLucide('unknown-device', HelpCircle),
};

/** The icon for a device type. */
export const deviceTypeIcon = (type: DeviceType): UserAgentIcon => DEVICE_TYPE_ICONS[type];
