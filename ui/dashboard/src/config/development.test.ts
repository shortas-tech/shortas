export {}; // mark this file as a module for --isolatedModules

describe('development config flags', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
    vi.resetModules();
  });

  it('isDevelopment is true when the mode is development', async () => {
    vi.resetModules();
    vi.stubEnv('MODE', 'development');
    const { isDevelopment } = await import('./development');
    expect(isDevelopment).toBe(true);
  });

  it('isDevelopment is false when the mode is production', async () => {
    vi.resetModules();
    vi.stubEnv('MODE', 'production');
    const { isDevelopment } = await import('./development');
    expect(isDevelopment).toBe(false);
  });

  it('useMockData is true only when REACT_APP_USE_MOCK_DATA is the string "true"', async () => {
    vi.resetModules();
    vi.stubEnv('REACT_APP_USE_MOCK_DATA', 'true');
    expect((await import('./development')).useMockData).toBe(true);

    vi.resetModules();
    vi.stubEnv('REACT_APP_USE_MOCK_DATA', 'false');
    expect((await import('./development')).useMockData).toBe(false);

    vi.resetModules();
    vi.stubEnv('REACT_APP_USE_MOCK_DATA', undefined);
    expect((await import('./development')).useMockData).toBe(false);
  });
});

describe('mock fixtures', async () => {
  const { mockAnalytics, mockRoutes, mockUserSettings } = await import('./development');

  it('mockAnalytics totals are internally consistent with its breakdowns', () => {
    const sumByCountry = mockAnalytics.clicks_by_country.reduce((sum: number, c: any) => sum + c.clicks, 0);
    expect(sumByCountry).toBeLessThanOrEqual(mockAnalytics.total_clicks);
    expect(mockAnalytics.clicks_by_date).toHaveLength(7);
  });

  it('mockRoutes each have a non-empty id and switch', () => {
    expect(mockRoutes.length).toBeGreaterThan(0);
    mockRoutes.forEach((route: any) => {
      expect(route.id).toBeTruthy();
      expect(route.switch).toBeTruthy();
      expect(route.properties).toBeDefined();
    });
  });

  it('mockUserSettings has the fields the settings UI expects', () => {
    expect(mockUserSettings.email).toContain('@');
    expect(Array.isArray(mockUserSettings.skip_tracking)).toBe(true);
  });
});
