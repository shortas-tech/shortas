import type { Mock } from 'vitest';
import MockAdapter from 'axios-mock-adapter';

vi.mock('../config/auth', () => ({
  getToken: vi.fn(),
  updateToken: vi.fn(),
  isAuthenticated: vi.fn(),
  isInitialized: vi.fn(),
}));

describe('api instance interceptors', () => {
  let auth: typeof import('../config/auth');
  let routerApi: typeof import('./api').routerApi;
  let publicApi: typeof import('./api').publicApi;
  let mock: MockAdapter;
  let publicMock: MockAdapter;

  beforeEach(async () => {
    vi.resetModules();
    auth = await import('../config/auth');
    const api = await import('./api');
    routerApi = api.routerApi;
    publicApi = api.publicApi;

    (auth.isInitialized as Mock).mockReturnValue(true);
    (auth.isAuthenticated as Mock).mockReturnValue(true);
    (auth.getToken as Mock).mockReturnValue('access-token');
    (auth.updateToken as Mock).mockResolvedValue(true);

    mock = new MockAdapter(routerApi);
    publicMock = new MockAdapter(publicApi);
  });

  afterEach(() => {
    mock.restore();
    publicMock.restore();
  });

  it('turns a 402 upgrade-required error into a hint naming the entitlement, and announces it', async () => {
    const denial = { key: 'custom_domains', value: 1, usage: 1 };
    mock.onPost('/domains').reply(402, { code: 'UPGRADE_REQUIRED', message: 'raw', entitlement: denial });
    const heard = vi.fn();
    const listener = (e: Event) => heard((e as CustomEvent).detail);
    window.addEventListener('shortas:upgrade-required', listener);

    const err: any = await routerApi.post('/domains', {}).catch((e) => e);
    window.removeEventListener('shortas:upgrade-required', listener);

    expect(err.response.status).toBe(402);
    expect(err.response.data.message).toBe(
      'Custom domains: your plan allows 1 and 1 are in use. Upgrade your plan to add more.'
    );
    expect(heard).toHaveBeenCalledWith(denial);
  });

  it('leaves other errors as they are', async () => {
    mock.onGet('/x').reply(403, { code: 'FORBIDDEN', message: 'nope' });
    const heard = vi.fn();
    window.addEventListener('shortas:upgrade-required', heard);
    const err: any = await routerApi.get('/x').catch((e) => e);
    window.removeEventListener('shortas:upgrade-required', heard);
    expect(err.response.data.message).toBe('nope');
    expect(heard).not.toHaveBeenCalled();
  });

  it('attaches a bearer token to authenticated requests', async () => {
    mock.onGet('/ping').reply((config) => {
      expect(config.headers?.Authorization).toBe('Bearer access-token');
      return [200, { ok: true }];
    });

    await routerApi.get('/ping');
  });

  it('refreshes the token before attaching it, falling back to the current token if refresh fails', async () => {
    (auth.updateToken as Mock).mockRejectedValue(new Error('refresh failed'));
    mock.onGet('/ping').reply((config) => {
      expect(config.headers?.Authorization).toBe('Bearer access-token');
      return [200, {}];
    });

    await routerApi.get('/ping');
    expect(auth.updateToken).toHaveBeenCalledWith(30);
  });

  it('rejects the request when auth is not initialized', async () => {
    (auth.isInitialized as Mock).mockReturnValue(false);
    mock.onGet('/ping').reply(200, {});

    await expect(routerApi.get('/ping')).rejects.toThrow(/not initialized/);
  });

  it('rejects the request when the user is not authenticated', async () => {
    (auth.isAuthenticated as Mock).mockReturnValue(false);
    mock.onGet('/ping').reply(200, {});

    await expect(routerApi.get('/ping')).rejects.toThrow(/not authenticated/);
  });

  it('rejects the request when no token is available', async () => {
    (auth.getToken as Mock).mockReturnValue(undefined);
    mock.onGet('/ping').reply(200, {});

    await expect(routerApi.get('/ping')).rejects.toThrow(/No authentication token/);
  });

  it('redirects to /logged-out on a 401 response', async () => {
    const original = window.location;
    // @ts-expect-error - jsdom location isn't directly reassignable
    delete window.location;
    window.location = { ...original, href: '' } as unknown as string & Location;

    mock.onGet('/secure').reply(401, { message: 'unauthorized' });

    await expect(routerApi.get('/secure')).rejects.toBeDefined();
    expect(window.location.href).toBe('/logged-out');

    window.location = original as unknown as string & Location;
  });

  it('shows the signed-out page when the provider says that the session has ended', async () => {
    const original = window.location;
    // @ts-expect-error - jsdom location isn't directly reassignable
    delete window.location;
    window.location = { ...original, href: '' } as unknown as string & Location;
    (auth.updateToken as Mock).mockRejectedValue(Object.assign(new Error('Session not active'), { error: 'invalid_grant' }));
    (auth.isAuthenticated as Mock).mockReturnValue(false);

    await expect(routerApi.get('/ping')).rejects.toThrow('Session not active');
    expect(window.location.href).toBe('/logged-out');

    window.location = original as unknown as string & Location;
  });

  it('renews an expired token before deciding that nobody is signed in', async () => {
    let expired = true;
    (auth.isAuthenticated as Mock).mockImplementation(() => !expired);
    (auth.updateToken as Mock).mockImplementation(async () => {
      expired = false;
      return true;
    });
    mock.onGet('/ping').reply(200, {});
    await expect(routerApi.get('/ping')).resolves.toBeDefined();
  });

  it('publicApi attaches a token when available but never rejects without one', async () => {
    publicMock.onGet('/public-thing').reply((config) => {
      expect(config.headers?.Authorization).toBe('Bearer access-token');
      return [200, {}];
    });
    await publicApi.get('/public-thing');

    (auth.isAuthenticated as Mock).mockReturnValue(false);
    publicMock.onGet('/public-thing-2').reply((config) => {
      expect(config.headers?.Authorization).toBeUndefined();
      return [200, {}];
    });
    await expect(publicApi.get('/public-thing-2')).resolves.toBeDefined();
  });
});

describe('apiService (real network path)', () => {
  let auth: typeof import('../config/auth');
  let api: typeof import('./api');
  let mock: MockAdapter;

  beforeEach(async () => {
    vi.resetModules();
    vi.stubEnv('REACT_APP_USE_MOCK_DATA', 'false');
    auth = await import('../config/auth');
    api = await import('./api');

    (auth.isInitialized as Mock).mockReturnValue(true);
    (auth.isAuthenticated as Mock).mockReturnValue(true);
    (auth.getToken as Mock).mockReturnValue('access-token');
    (auth.updateToken as Mock).mockResolvedValue(true);

    mock = new MockAdapter(api.routerApi);
  });

  afterEach(() => {
    mock.restore();
    vi.unstubAllEnvs();
  });

  it('routes.list forwards params and returns the server pagination envelope', async () => {
    mock.onGet('/workspaces/ws-1/routes').reply((config) => {
      expect(config.params).toEqual({ page: 2, page_size: 10 });
      return [200, { data: [{ id: 'r1' }], pagination: { page: 2, page_size: 10, total_count: 11, total_pages: 2 } }];
    });

    const result = await api.apiService.routes.list('ws-1', { page: 2, page_size: 10 });
    expect(result.data).toEqual([{ id: 'r1' }]);
    expect(result.pagination.total_pages).toBe(2);
  });

  it('routes.list forwards the sort order', async () => {
    mock.onGet('/workspaces/ws-1/routes').reply((config) => {
      expect(config.params).toEqual({ page: 1, page_size: 50, sort: 'link_asc', status: 'Blocked' });
      return [200, { data: [], pagination: { page: 1, page_size: 50, total_count: 0, total_pages: 0 } }];
    });
    await api.apiService.routes.list('ws-1', { page: 1, page_size: 50, sort: 'link_asc', status: 'Blocked' });
  });

  it('clickstream.getRouteClicks asks for the given routes and keys clicks by route id', async () => {
    const from = new Date('2026-12-01T00:00:00Z');
    const to = new Date('2026-12-08T00:00:00Z');
    mock.onGet('/workspaces/ws-1/stats/top-routes').reply((config) => {
      expect(config.params).toEqual({ route_ids: 'r1,r2', from: '2026-12-01', to: '2026-12-08' });
      return [200, [{ route_id: 'r1', link: 'a', clicks: 42 }]];
    });

    const counts = await api.apiService.clickstream.getRouteClicks('ws-1', ['r1', 'r2'], from, to);
    expect(counts).toEqual({ r1: 42 });
  });

  it('clickstream.getRouteClicks makes no request for no routes', async () => {
    const counts = await api.apiService.clickstream.getRouteClicks('ws-1', [], new Date(), new Date());
    expect(counts).toEqual({});
    expect(mock.history.get).toHaveLength(0);
  });

  it('routes.create POSTs the route body and returns the created route', async () => {
    mock.onPost('/workspaces/ws-1/routes').reply((config) => {
      expect(JSON.parse(config.data)).toEqual({ switch: 'main', link: 'abc' });
      return [201, { id: 'r1', switch: 'main', link: 'abc' }];
    });

    const result = await api.apiService.routes.create('ws-1', { switch: 'main', link: 'abc' } as any);
    expect(result.id).toBe('r1');
  });

  it('names the workspace in the path of every request for routes, clicks and statistics', async () => {
    mock.onAny().reply(200, {});
    const { routes, clickstream, plans, workspaces } = api.apiService;
    await routes.get('w', 'r');
    await routes.update('w', 'r', {});
    await routes.move('w', 'r', 'w2');
    await routes.delete('w', 'r');
    await routes.suggestLink('w', 'd');
    await routes.qr.getSettings('w', 'r');
    await routes.qr.updateSettings('w', 'r', {} as any);
    await routes.qr.getUploadUrl('w', 'r');
    await routes.qr.getLogoUploadUrl('w', 'r', 'png');
    await plans.swapRoute('w', 'r', 'r2');
    await clickstream.getAll('w', { route_id: 'r' });
    await clickstream.getStats('w');
    await clickstream.getSummaryStats('w', { route_id: 'r' });
    await workspaces.getCounters('w');
    const sent = [...mock.history.get, ...mock.history.post, ...mock.history.put, ...mock.history.delete].map(
      (r) => `${r.method} ${r.url}`
    );
    expect(sent.sort()).toEqual([
      'delete /workspaces/w/routes/r',
      'get /workspaces/w/clickstream',
      'get /workspaces/w/counters',
      'get /workspaces/w/routes/r',
      'get /workspaces/w/routes/r/qr/settings',
      'get /workspaces/w/routes/suggest-link',
      'get /workspaces/w/stats',
      'get /workspaces/w/stats/summary',
      'post /workspaces/w/routes/r/move',
      'post /workspaces/w/routes/r/qr/logo-upload-url',
      'post /workspaces/w/routes/r/qr/upload-url',
      'post /workspaces/w/routes/r/swap',
      'put /workspaces/w/routes/r',
      'put /workspaces/w/routes/r/qr/settings',
    ]);
    const all = Object.values(mock.history).flat();
    expect(all.some((r) => 'workspace_id' in (r.params ?? {}))).toBe(false);
    const move = mock.history.post.find((r) => r.url?.endsWith('/move'));
    expect(JSON.parse(move!.data)).toEqual({ workspace_id: 'w2' });
  });

  it('plans.mine asks for a sync only when told to', async () => {
    const seen: unknown[] = [];
    mock.onGet('/user/plan').reply((config) => {
      seen.push(config.params);
      return [200, { plan: { key: 'free' }, billing: { enabled: true, purchasable: ['pro'], subscription: null } }];
    });

    const plan = await api.apiService.plans.mine();
    await api.apiService.plans.mine({ sync: true });
    expect(plan.billing?.purchasable).toEqual(['pro']);
    expect(seen).toEqual([undefined, { sync: 1 }]);
  });

  it('billing.checkout posts the plan and returns the checkout URL', async () => {
    mock.onPost('/billing/checkout').reply((config) => {
      expect(JSON.parse(config.data)).toEqual({ plan: 'pro' });
      return [200, { url: 'https://polar.test/checkout' }];
    });
    await expect(api.apiService.billing.checkout('pro')).resolves.toBe('https://polar.test/checkout');
  });

  it('billing.checkout rejects with the response on a conflict', async () => {
    mock.onPost('/billing/checkout').reply(409, { code: 'CONFLICT', message: 'already subscribed' });
    const err: any = await api.apiService.billing.checkout('pro').catch((e) => e);
    expect(err.response.status).toBe(409);
  });

  it('billing.portal returns the portal URL', async () => {
    mock.onPost('/billing/portal').reply(200, { url: 'https://polar.test/portal' });
    await expect(api.apiService.billing.portal()).resolves.toBe('https://polar.test/portal');
  });

  it('routes.list propagates a server error', async () => {
    mock.onGet('/workspaces/ws-1/routes').reply(500, { message: 'db down' });
    await expect(api.apiService.routes.list('ws-1')).rejects.toBeDefined();
  });

  it('analytics.getOverview maps country codes to display names on the real path', async () => {
    const aggregatorMock = new MockAdapter(api.aggregatorApi);
    aggregatorMock.onGet('/analytics/overview').reply(200, {
      total_clicks: 10,
      unique_clicks: 8,
      clicks_by_date: [],
      clicks_by_country: [{ country: 'us', clicks: 5 }],
    });

    const result = await api.apiService.analytics.getOverview();
    expect(result.clicks_by_country[0].country).toBe('United States');
    aggregatorMock.restore();
  });
});

describe('apiService (mock-data path)', () => {
  let api: typeof import('./api');

  beforeEach(async () => {
    vi.resetModules();
    vi.stubEnv('REACT_APP_USE_MOCK_DATA', 'true');
    api = await import('./api');
  });

  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('routes.list paginates the in-memory mock routes instead of calling the network', async () => {
    const result = await api.apiService.routes.list('ws-1', { page: 1, page_size: 2 });
    expect(result.data.length).toBeLessThanOrEqual(2);
    expect(result.pagination.total_count).toBeGreaterThan(0);
  });

  it('analytics.getOverview returns the static mock analytics payload', async () => {
    const result = await api.apiService.analytics.getOverview();
    expect(result.total_clicks).toBeGreaterThan(0);
    expect(Array.isArray(result.clicks_by_country)).toBe(true);
  });
});
