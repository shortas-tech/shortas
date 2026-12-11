import { render } from '@testing-library/react';
import {
  browserIcon,
  ChromeIcon,
  deviceTypeIcon,
  GenericBrowserIcon,
  GenericOsIcon,
  osIcon,
  SafariIcon,
  AppleIcon,
  WindowsIcon,
  AndroidIcon,
  LinuxIcon,
  ChromeOsIcon,
  FirefoxIcon,
  EdgeIcon,
  OperaIcon,
  SamsungInternetIcon,
  UserAgentIcon,
} from './UserAgentIcons';
import { DeviceType } from '../utils/deviceType';

describe('browserIcon', () => {
  it('gives Safari and Mobile Safari the same icon', () => {
    expect(browserIcon('Mobile Safari')).toBe(browserIcon('Safari'));
    expect(browserIcon('Safari')).toBe(SafariIcon);
  });

  it('gives Chrome Mobile iOS the Chrome icon', () => {
    expect(browserIcon('Chrome Mobile iOS')).toBe(ChromeIcon);
  });

  it('gives an unrecognised browser the generic icon', () => {
    expect(browserIcon('Instagram')).toBe(GenericBrowserIcon);
    expect(browserIcon(null)).toBe(GenericBrowserIcon);
  });

  it('ignores case', () => {
    expect(browserIcon('samsung INTERNET')).toBe(SamsungInternetIcon);
  });
});

describe('osIcon', () => {
  it.each([
    ['iOS', AppleIcon],
    ['Mac OS X', AppleIcon],
    ['Windows', WindowsIcon],
    ['Android', AndroidIcon],
    ['Ubuntu', LinuxIcon],
    ['Chrome OS', ChromeOsIcon],
    ['Other', GenericOsIcon],
    ['_unknown', GenericOsIcon],
  ])('%s', (family, expected) => {
    expect(osIcon(family)).toBe(expected);
  });
});

describe('every icon', () => {
  const types: DeviceType[] = ['desktop', 'mobile', 'tablet', 'bot', 'unknown'];
  const icons: [string, UserAgentIcon][] = [
    ...[ChromeIcon, SafariIcon, FirefoxIcon, EdgeIcon, OperaIcon, SamsungInternetIcon, GenericBrowserIcon].map(
      (I) => [I.displayName ?? '', I] as [string, UserAgentIcon]
    ),
    ...[AppleIcon, WindowsIcon, AndroidIcon, LinuxIcon, ChromeOsIcon, GenericOsIcon].map(
      (I) => [I.displayName ?? '', I] as [string, UserAgentIcon]
    ),
    ...types.map((t) => [t, deviceTypeIcon(t)] as [string, UserAgentIcon]),
  ];

  it.each(icons)('%s is hidden from screen readers and loads nothing', (_, Icon) => {
    const { container } = render(<Icon />);
    const svg = container.querySelector('svg');
    expect(svg).not.toBeNull();
    expect(svg).toHaveAttribute('aria-hidden', 'true');
    expect(container.querySelector('img, image, use, [href], [src]')).toBeNull();
    expect(container.innerHTML).not.toMatch(/url\(|https?:\/\/(?!www\.w3\.org\/2000\/svg)/);
  });

  it('gives each device type its own icon', () => {
    const names = types.map((t) => {
      const Icon = deviceTypeIcon(t);
      return render(<Icon />).container.querySelector('svg')?.getAttribute('data-icon');
    });
    expect(new Set(names).size).toBe(types.length);
  });
});
