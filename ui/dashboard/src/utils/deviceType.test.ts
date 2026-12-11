import { classifyDeviceType, deviceModelLabel, DeviceType, UserAgentFields } from './deviceType';

describe('classifyDeviceType', () => {
  const cases: [string, UserAgentFields, DeviceType][] = [
    ['bot flag wins over a desktop OS', { os: 'Windows', browser: 'Chrome', device: 'Other', isBot: true }, 'bot'],
    ['bot flag wins over a phone', { os: 'iOS', browser: 'Mobile Safari', device: 'iPhone', isBot: true }, 'bot'],
    ['crawler device model', { os: 'Linux', browser: 'Googlebot', device: 'Spider' }, 'bot'],
    ['iPhone', { os: 'iOS', browser: 'Mobile Safari', device: 'iPhone' }, 'mobile'],
    ['Android with Chrome Mobile', { os: 'Android', browser: 'Chrome Mobile', device: 'Pixel 8' }, 'mobile'],
    ['iPad', { os: 'iOS', browser: 'Mobile Safari', device: 'iPad' }, 'tablet'],
    ['Android with Chrome', { os: 'Android', browser: 'Chrome', device: 'SM-T870' }, 'tablet'],
    ['Android with Firefox', { os: 'Android', browser: 'Firefox', device: 'Generic Android Tablet' }, 'tablet'],
    ['Android phone with Samsung Internet', { os: 'Android', browser: 'Samsung Internet', device: 'Samsung SM-S911B' }, 'mobile'],
    ['Android with an in-app browser', { os: 'Android', browser: 'Instagram', device: 'Pixel 8' }, 'mobile'],
    ['Android with no browser', { os: 'Android', device: 'Pixel 8' }, 'mobile'],
    ['Android with an unknown browser', { os: 'Android', browser: '_unknown' }, 'mobile'],
    ['Windows', { os: 'Windows', browser: 'Edge', device: 'Other' }, 'desktop'],
    ['Mac', { os: 'Mac OS X', browser: 'Safari', device: 'Mac' }, 'desktop'],
    ['Linux', { os: 'Linux', browser: 'Firefox' }, 'desktop'],
    ['Chrome OS', { os: 'Chrome OS', browser: 'Chrome' }, 'desktop'],
    ['Other OS', { os: 'Other', browser: 'Other', device: 'Other' }, 'unknown'],
    ['unrecorded OS', { os: '_unknown' }, 'unknown'],
    ['empty fields', {}, 'unknown'],
    ['names in a different case', { os: 'ANDROID', browser: 'chrome mobile', device: 'IPHONE' }, 'mobile'],
    ['iPad in a different case', { os: 'ios', device: 'ipad' }, 'tablet'],
    ['desktop OS in a different case', { os: 'mac os x' }, 'desktop'],
  ];

  it.each(cases)('%s', (_, fields, expected) => {
    expect(classifyDeviceType(fields)).toBe(expected);
  });
});

describe('deviceModelLabel', () => {
  it.each([['iPhone', 'iPhone'], ['Galaxy S23', 'Galaxy S23'], ['Other', null], ['_unknown', null], ['', null], [null, null], ['Spider', null]])(
    '%s -> %s',
    (device, expected) => {
      expect(deviceModelLabel(device)).toBe(expected);
    }
  );
});
