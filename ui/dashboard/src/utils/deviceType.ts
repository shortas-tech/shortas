/** The kind of device a click came from. */
export type DeviceType = 'desktop' | 'mobile' | 'tablet' | 'bot' | 'unknown';

/** What the user-agent parser recorded for a click. The browser is optional
 * because aggregated device stats do not carry it. */
export interface UserAgentFields {
  os?: string | null;
  browser?: string | null;
  device?: string | null;
  isBot?: boolean | null;
}

export const DEVICE_TYPE_LABELS: Record<DeviceType, string> = {
  desktop: 'Desktop',
  mobile: 'Mobile',
  tablet: 'Tablet',
  bot: 'Bot',
  unknown: 'Unknown',
};

const MOBILE_OS = new Set(['ios', 'windows phone', 'kaios', 'blackberry os']);
// Browsers the parser names differently on phones ("Chrome Mobile") and on
// tablets ("Chrome"). Others, such as Samsung Internet or in-app browsers,
// carry the same name on both, so they say nothing about the screen.
const TABLET_BROWSERS = new Set(['chrome', 'chromium', 'firefox', 'edge', 'opera']);
const DESKTOP_OS = new Set(['windows', 'mac os x', 'linux', 'ubuntu', 'fedora', 'chrome os', 'freebsd']);

const norm = (value?: string | null) => (value ?? '').trim().toLowerCase();

/** Classifies a click by device type from its parsed user-agent fields. The
 * raw User-Agent is not recorded, so this works from the parser's families:
 * Android tablets are told apart from phones by their browser, which the
 * parser reports without "Mobile" (e.g. "Chrome", not "Chrome Mobile") for
 * the browsers that have a separate mobile name. */
export const classifyDeviceType = ({ os, browser, device, isBot }: UserAgentFields): DeviceType => {
  const osName = norm(os);
  const browserName = norm(browser);
  const deviceName = norm(device);

  if (isBot || deviceName === 'spider') return 'bot';
  if (deviceName === 'ipad' || osName === 'ipados') return 'tablet';
  if (osName === 'android') return TABLET_BROWSERS.has(browserName) ? 'tablet' : 'mobile';
  if (MOBILE_OS.has(osName)) return 'mobile';
  if (DESKTOP_OS.has(osName)) return 'desktop';
  return 'unknown';
};

/** The parser's device model, or null when it carries no information. */
export const deviceModelLabel = (device?: string | null): string | null => {
  const name = (device ?? '').trim();
  return ['', 'other', '_unknown', 'unknown', 'spider'].includes(name.toLowerCase()) ? null : name;
};
