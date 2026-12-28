import { entitlementLabel, formatLimit, formatResetDate, hasRoom, isEnabled, isOverClickLimit, upgradeMessage } from './plans';

describe('plan helpers', () => {
  it('reads flags and limits, treating missing keys as not included', () => {
    expect(isEnabled({ conversions: true }, 'conversions')).toBe(true);
    expect(isEnabled({ conversions: false }, 'conversions')).toBe(false);
    expect(isEnabled({}, 'conversions')).toBe(false);
    expect(isEnabled(undefined, 'conversions')).toBe(false);
    expect(isEnabled({ custom_domains: null }, 'custom_domains')).toBe(true);
    expect(isEnabled({ custom_domains: 0 }, 'custom_domains')).toBe(false);
  });

  it('knows whether one more fits', () => {
    expect(hasRoom({ custom_domains: 3 }, 'custom_domains', 2)).toBe(true);
    expect(hasRoom({ custom_domains: 3 }, 'custom_domains', 3)).toBe(false);
    expect(hasRoom({ custom_domains: null }, 'custom_domains', 1000)).toBe(true);
    expect(hasRoom({}, 'custom_domains', 0)).toBe(false);
  });

  it('formats limits and upgrade hints', () => {
    expect(formatLimit(null)).toBe('Unlimited');
    expect(formatLimit(3)).toBe('3');
    expect(formatLimit(false)).toBe('Not included');
    expect(upgradeMessage({ key: 'conversions', value: false })).toBe(
      'Conversion tracking is not included in your plan. Upgrade your plan to use it.'
    );
  });

  it('labels the route and click limits and counts room for routes', () => {
    expect(entitlementLabel('routes')).toBe('Routes');
    expect(entitlementLabel('monthly_clicks')).toBe('Clicks this month');
    expect(hasRoom({ routes: 50 }, 'routes', 49)).toBe(true);
    expect(hasRoom({ routes: 50 }, 'routes', 50)).toBe(false);
    expect(hasRoom({ routes: null }, 'routes', 10_000)).toBe(true);
    expect(hasRoom({}, 'routes', 0)).toBe(false);
  });

  it('pauses analytics only once clicks exceed the limit', () => {
    const resetsAt = '2027-01-01T00:00:00Z';
    expect(isOverClickLimit({ monthly_clicks: 10_000 }, { used: 10_001, resets_at: resetsAt })).toBe(true);
    expect(isOverClickLimit({ monthly_clicks: 10_000 }, { used: 10_000, resets_at: resetsAt })).toBe(false);
    expect(isOverClickLimit({ monthly_clicks: null }, { used: 10 ** 9, resets_at: resetsAt })).toBe(false);
    expect(isOverClickLimit({ monthly_clicks: 10 }, { used: null, resets_at: resetsAt })).toBe(false);
    expect(isOverClickLimit({ monthly_clicks: 10 }, undefined)).toBe(false);
    expect(formatResetDate(resetsAt)).toBe('January 1');
    expect(upgradeMessage({ key: 'monthly_clicks', value: 10_000, usage: 12_000 })).toMatch(
      /^Analytics are paused: 12,000 clicks this month exceed your plan's 10,000\./
    );
  });
});
