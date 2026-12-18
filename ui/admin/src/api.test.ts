import { formatValue, parseGrant, shortUrl } from './api';

jest.mock('./config/keycloak', () => ({ token: async () => undefined }));

describe('parseGrant', () => {
  it('accepts flags as true or false', () => {
    expect(parseGrant('mcp', 'true')).toBe(true);
    expect(parseGrant('conversions', ' Off ')).toBe(false);
    expect(() => parseGrant('mcp', '1')).toThrow("'mcp' is a feature");
  });

  it('accepts limits as whole numbers or unlimited', () => {
    expect(parseGrant('routes', '0')).toBe(0);
    expect(parseGrant('monthly_clicks', '250000')).toBe(250000);
    expect(parseGrant('workspaces', 'unlimited')).toBeNull();
    for (const bad of ['-1', '1.5', 'true', '', 'lots']) {
      expect(() => parseGrant('routes', bad)).toThrow("'routes' is a limit");
    }
  });
});

it('formats values', () => {
  expect(formatValue(null)).toBe('unlimited');
  expect(formatValue(true)).toBe('on');
  expect(formatValue(undefined)).toBe('—');
});

it('builds short URLs', () => {
  expect(shortUrl({ domain: 'go.acme.com', link: '/spring' })).toBe('https://go.acme.com/spring');
});
