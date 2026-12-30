export {}; // mark this file as a module for --isolatedModules

const mockManager = {
  getUser: vi.fn(),
  signinRedirect: vi.fn(() => Promise.resolve()),
  signinRedirectCallback: vi.fn(),
  signinSilent: vi.fn(),
  signoutRedirect: vi.fn(() => Promise.resolve()),
  removeUser: vi.fn(() => Promise.resolve()),
};
// A plain constructor: mockReset resets vi.fn implementations between tests.
const managerSettings: Record<string, any>[] = [];
vi.mock('oidc-client-ts', () => ({
  UserManager: function UserManager(settings: Record<string, any>) {
    managerSettings.push(settings);
    return mockManager;
  },
}));

/** A JWT with `claims` (unsigned: the app does not check signatures). */
const jwt = (claims: object) => `h.${btoa(JSON.stringify(claims)).replace(/=+$/, '')}.s`;

const user = (over: Record<string, unknown> = {}) => ({
  access_token: jwt({ sub: 'u1', realm_access: { roles: ['admin'] } }),
  id_token: 'id-token',
  profile: { sub: 'u1', email: 'ana@example.com', name: 'Ana', preferred_username: 'ana' },
  expired: false,
  expires_in: 300,
  state: undefined,
  ...over,
});

const env = (vars: Record<string, string>) => {
  window.__APP_ENV__ = vars;
};

async function freshAuth(): Promise<typeof import('./auth')> {
  vi.resetModules();
  return import('./auth');
}

beforeEach(() => {
  vi.clearAllMocks();
  managerSettings.length = 0;
  mockManager.getUser.mockResolvedValue(null);
  mockManager.signinRedirect.mockResolvedValue(undefined);
  sessionStorage.clear();
  window.history.replaceState({}, '', '/dashboard');
  env({});
});

describe('settings', () => {
  it('keeps working from the old Keycloak variables alone', async () => {
    env({
      REACT_APP_KEYCLOAK_URL: 'https://auth.shortas.work/',
      REACT_APP_KEYCLOAK_REALM: 'shortas',
      REACT_APP_KEYCLOAK_CLIENT_ID: 'shortas-dashboard',
    });
    expect((await freshAuth()).authSettings()).toEqual({
      provider: 'keycloak',
      authority: 'https://auth.shortas.work/realms/shortas',
      clientId: 'shortas-dashboard',
      cognitoDomain: '',
    });
  });

  it('treats the empty AUTH_* values the entrypoint writes as unset', async () => {
    env({
      REACT_APP_KEYCLOAK_URL: 'https://auth.shortas.work',
      REACT_APP_KEYCLOAK_REALM: 'shortas',
      REACT_APP_KEYCLOAK_CLIENT_ID: 'shortas-dashboard',
      REACT_APP_AUTH_PROVIDER: '',
      REACT_APP_AUTH_AUTHORITY: '',
      REACT_APP_AUTH_CLIENT_ID: '',
      REACT_APP_AUTH_COGNITO_DOMAIN: '',
    });
    expect((await freshAuth()).authSettings()).toMatchObject({
      provider: 'keycloak',
      authority: 'https://auth.shortas.work/realms/shortas',
      clientId: 'shortas-dashboard',
    });
  });

  it('reads the Cognito pool, client and login domain', async () => {
    env({
      REACT_APP_AUTH_PROVIDER: 'cognito',
      REACT_APP_AUTH_AUTHORITY: 'https://cognito-idp.eu-west-1.amazonaws.com/eu-west-1_abc',
      REACT_APP_AUTH_CLIENT_ID: 'dash123',
      REACT_APP_AUTH_COGNITO_DOMAIN: 'https://prod-shortas-auth.auth.eu-west-1.amazoncognito.com/',
    });
    expect((await freshAuth()).authSettings()).toEqual({
      provider: 'cognito',
      authority: 'https://cognito-idp.eu-west-1.amazonaws.com/eu-west-1_abc',
      clientId: 'dash123',
      cognitoDomain: 'https://prod-shortas-auth.auth.eu-west-1.amazoncognito.com',
    });
  });

  it('signs in with the code flow and comes back to /callback on either provider', async () => {
    const { userManagerSettings } = await freshAuth();
    const s = userManagerSettings(
      { provider: 'cognito', authority: 'https://pool', clientId: 'c', cognitoDomain: 'https://login' },
      'https://app.shortas.com'
    );
    expect(s).toMatchObject({
      authority: 'https://pool',
      client_id: 'c',
      redirect_uri: 'https://app.shortas.com/callback',
      post_logout_redirect_uri: 'https://app.shortas.com/logged-out',
      response_type: 'code',
      scope: 'openid email profile',
    });
  });

  it('builds the Cognito logout URL, which discovery does not publish', async () => {
    const { cognitoLogoutUrl } = await freshAuth();
    expect(
      cognitoLogoutUrl(
        { provider: 'cognito', authority: 'https://pool', clientId: 'dash 1', cognitoDomain: 'https://login.example' },
        'https://app.shortas.com'
      )
    ).toBe('https://login.example/logout?client_id=dash%201&logout_uri=https%3A%2F%2Fapp.shortas.com%2Flogged-out');
  });
});

describe('who the user is', () => {
  it('takes Keycloak roles from realm_access and nothing else', async () => {
    const { userInfoOf } = await freshAuth();
    expect(userInfoOf('keycloak', user())).toEqual({
      sub: 'u1',
      username: 'ana',
      email: 'ana@example.com',
      name: 'Ana',
      roles: ['admin'],
    });
    const groupsOnly = user({ access_token: jwt({ 'cognito:groups': ['admin'] }) });
    expect(userInfoOf('keycloak', groupsOnly).roles).toEqual([]);
  });

  it('takes Cognito roles from the groups in the access token', async () => {
    const { userInfoOf } = await freshAuth();
    const cognito = user({
      access_token: jwt({ sub: 'u2', 'cognito:groups': ['admin', 'user'], realm_access: { roles: ['x'] } }),
      profile: { sub: 'u2', email: 'root@example.com', 'cognito:username': 'root' },
    });
    expect(userInfoOf('cognito', cognito)).toEqual({
      sub: 'u2',
      username: 'root',
      email: 'root@example.com',
      name: undefined,
      roles: ['admin', 'user'],
    });
  });

  it('has no username where Cognito uses the ID as one', async () => {
    const { userInfoOf } = await freshAuth();
    const cognito = user({
      access_token: jwt({ sub: 'u3', username: 'u3' }),
      profile: { sub: 'u3', email: 'ana@example.com', 'cognito:username': 'u3' },
    });
    expect(userInfoOf('cognito', cognito).username).toBeUndefined();
  });

  it('has no roles when signed out', async () => {
    expect((await freshAuth()).userInfoOf('cognito', null)).toEqual({ roles: [] });
  });
});

describe('starting the session', () => {
  const { origin } = window.location;
  const open = (path: string) => window.history.replaceState({}, '', path);
  const COGNITO = {
    REACT_APP_AUTH_PROVIDER: 'cognito',
    REACT_APP_AUTH_AUTHORITY: 'https://pool',
    REACT_APP_AUTH_CLIENT_ID: 'c',
    REACT_APP_AUTH_COGNITO_DOMAIN: 'https://login.example/',
  };
  /** What the client throws when the provider answers with an error. */
  const refusal = (error: string, state?: object) => Object.assign(new Error(error), { error, state });

  it('finishes a sign-in that came back and goes on to where the user was going', async () => {
    open('/callback?code=c&state=s');
    mockManager.signinRedirectCallback.mockResolvedValue(user({ state: { returnTo: `${origin}/routes?q=a` } }));
    const auth = await freshAuth();
    await expect(auth.initAuth()).resolves.toBe(true);
    expect(window.location.pathname + window.location.search).toBe('/routes?q=a');
    expect(auth.getToken()).toBe(user().access_token);
    expect(auth.hasRole('admin')).toBe(true);
  });

  it.each([undefined, 'https://evil.example/x', `${origin}.evil.example/x`, `${origin}/signup`, `${origin}/logged-out`])(
    'goes to the dashboard instead of returning to %s',
    async (returnTo) => {
      open('/callback?code=c&state=s');
      mockManager.signinRedirectCallback.mockResolvedValue(user({ state: { returnTo } }));
      await (await freshAuth()).initAuth();
      expect(window.location.pathname).toBe('/dashboard');
    }
  );

  it('restores the session of this tab', async () => {
    mockManager.getUser.mockResolvedValue(user());
    const auth = await freshAuth();
    await expect(auth.initAuth()).resolves.toBe(true);
    expect(mockManager.signinRedirect).not.toHaveBeenCalled();
  });

  it.each([
    ['/ai', '/ai'],
    ['/routes?q=a', '/routes?q=a'],
    ['/?upgrade=pro', '/dashboard'],
  ])('leads from %s straight to sign-in and back to %s, on either provider', async (path, back) => {
    for (const vars of [{}, COGNITO]) {
      mockManager.signinRedirect.mockClear();
      env(vars);
      open(path);
      await expect((await freshAuth()).initAuth()).resolves.toBeNull();
      expect(mockManager.signinRedirect.mock.calls).toEqual([
        [{ state: { returnTo: `${origin}${back}` }, redirectMethod: 'replace' }],
      ]);
    }
  });

  it('asks the provider again each time, so a session from another tab is found', async () => {
    await (await freshAuth()).initAuth();
    await (await freshAuth()).initAuth();
    expect(mockManager.signinRedirect).toHaveBeenCalledTimes(2);
  });

  it('shows the signed-out page without asking the provider or using what is left of a session', async () => {
    open('/logged-out');
    mockManager.getUser.mockResolvedValue(user());
    await expect((await freshAuth()).initAuth()).resolves.toBe(false);
    expect(mockManager.signinRedirect).not.toHaveBeenCalled();
  });

  it('checks quietly for a session on an invitation, and shows it either way', async () => {
    open('/invite/t1');
    await expect((await freshAuth()).initAuth()).resolves.toBeNull();
    const state = { returnTo: `${origin}/invite/t1`, noSession: 'show-page' };
    expect(mockManager.signinRedirect).toHaveBeenCalledWith({ prompt: 'none', state, redirectMethod: 'replace' });

    for (const code of ['login_required', 'interaction_required']) {
      mockManager.signinRedirect.mockClear();
      open(`/callback?error=${code}&state=s`);
      mockManager.signinRedirectCallback.mockRejectedValue(refusal(code, state));
      await expect((await freshAuth()).initAuth()).resolves.toBe(false);
      expect(window.location.pathname).toBe('/invite/t1');
      expect(mockManager.signinRedirect).not.toHaveBeenCalled();
    }
  });

  describe('/signup', () => {
    const state = { returnTo: `${origin}/dashboard`, noSession: 'sign-up' };

    it('checks quietly for a session first, and opens the dashboard with one', async () => {
      open('/signup');
      await expect((await freshAuth()).initAuth()).resolves.toBeNull();
      expect(mockManager.signinRedirect.mock.calls).toEqual([[{ prompt: 'none', state, redirectMethod: 'replace' }]]);

      open('/callback?code=c&state=s');
      mockManager.signinRedirectCallback.mockResolvedValue(user({ state }));
      await expect((await freshAuth()).initAuth()).resolves.toBe(true);
      expect(window.location.pathname).toBe('/dashboard');
    });

    it('opens the register form of Keycloak without a session', async () => {
      open('/callback?error=login_required&state=s');
      mockManager.signinRedirectCallback.mockRejectedValue(refusal('login_required', state));
      await expect((await freshAuth()).initAuth()).resolves.toBeNull();
      expect(mockManager.signinRedirect.mock.calls).toEqual([
        [{ prompt: 'create', state: { returnTo: `${origin}/dashboard` }, redirectMethod: 'replace' }],
      ]);
    });

    it('opens the register form of Cognito without a session', async () => {
      env(COGNITO);
      open('/callback?error=login_required&state=s');
      mockManager.signinRedirectCallback.mockRejectedValue(refusal('login_required', state));
      await expect((await freshAuth()).initAuth()).resolves.toBeNull();
      expect(managerSettings.at(-1)).toMatchObject({
        client_id: 'c',
        redirect_uri: `${origin}/callback`,
        metadataSeed: { authorization_endpoint: 'https://login.example/signup' },
      });
      expect(mockManager.signinRedirect.mock.calls).toEqual([
        [{ state: { returnTo: `${origin}/dashboard` }, redirectMethod: 'replace' }],
      ]);
    });

    it('opens sign-in when the provider needs something from a known user', async () => {
      open('/callback?error=interaction_required&state=s');
      mockManager.signinRedirectCallback.mockRejectedValue(refusal('interaction_required', state));
      await expect((await freshAuth()).initAuth()).resolves.toBeNull();
      expect(mockManager.signinRedirect.mock.calls).toEqual([
        [{ state: { returnTo: `${origin}/dashboard` }, redirectMethod: 'replace' }],
      ]);
    });
  });

  it.each([
    ['an attempt the browser no longer knows', new Error('No matching state found in storage'), '/callback?code=c&state=old', '/dashboard'],
    ['a refused sign-in', refusal('access_denied', { returnTo: `${origin}/ai` }), '/callback?error=access_denied&state=s', '/ai'],
    ['a sign-in answered like a quiet check', refusal('login_required', { returnTo: `${origin}/ai` }), '/callback?error=login_required&state=s', '/ai'],
    ['an error without a state', new Error('No state in response'), '/callback?error=server_error', '/dashboard'],
  ])('stops after %s, and tries again only when the page is loaded again', async (_, error, address, after) => {
    open(address);
    mockManager.signinRedirectCallback.mockRejectedValue(error);
    await expect((await freshAuth()).initAuth()).rejects.toThrow(/Sign-in is not available/);
    expect(mockManager.signinRedirect).not.toHaveBeenCalled();
    expect(window.location.pathname).toBe(after);

    await expect((await freshAuth()).initAuth()).resolves.toBeNull();
    expect(mockManager.signinRedirect).toHaveBeenCalledTimes(1);
  });

  it('says so when the provider cannot be reached', async () => {
    mockManager.signinRedirect.mockRejectedValueOnce(new Error('Failed to fetch'));
    await expect((await freshAuth()).initAuth()).rejects.toThrow(/Sign-in is not available/);
  });

  it('keeps the page in the history when the user chose to sign in', async () => {
    open('/invite/t1');
    await (await freshAuth()).login(window.location.href);
    expect(mockManager.signinRedirect).toHaveBeenCalledWith({ state: { returnTo: `${origin}/invite/t1` } });
  });

  it('renews an expired session with the refresh token', async () => {
    mockManager.getUser.mockResolvedValue(user({ expired: true }));
    mockManager.signinSilent.mockResolvedValue(user());
    await expect((await freshAuth()).initAuth()).resolves.toBe(true);
    expect(mockManager.signinSilent).toHaveBeenCalled();
  });
});

describe('tokens and signing out', () => {
  it('renews only when the token expires within minValidity', async () => {
    mockManager.getUser.mockResolvedValue(user({ expires_in: 300 }));
    const auth = await freshAuth();
    await auth.initAuth();
    await expect(auth.updateToken(30)).resolves.toBe(false);
    mockManager.signinSilent.mockResolvedValue(user({ access_token: 'new' }));
    await expect(auth.updateToken(600)).resolves.toBe(true);
    expect(auth.getToken()).toBe('new');
  });

  it('signs out of Keycloak through its end-session endpoint', async () => {
    mockManager.getUser.mockResolvedValue(user());
    const auth = await freshAuth();
    await auth.initAuth();
    await auth.logout();
    expect(mockManager.signoutRedirect).toHaveBeenCalledWith({ id_token_hint: 'id-token' });
    expect(auth.isAuthenticated()).toBe(false);
  });

  it('signs out of Cognito through its logout endpoint', async () => {
    env({
      REACT_APP_AUTH_PROVIDER: 'cognito',
      REACT_APP_AUTH_AUTHORITY: 'https://pool',
      REACT_APP_AUTH_CLIENT_ID: 'c',
      REACT_APP_AUTH_COGNITO_DOMAIN: 'https://login.example',
    });
    mockManager.getUser.mockResolvedValue(user());
    const assign = vi.fn();
    const original = window.location;
    // @ts-expect-error - jsdom location isn't directly reassignable
    delete window.location;
    window.location = { ...original, assign } as unknown as string & Location;
    try {
      const auth = await freshAuth();
      await auth.initAuth();
      await auth.logout();
      expect(mockManager.signoutRedirect).not.toHaveBeenCalled();
      expect(assign).toHaveBeenCalledWith(
        `https://login.example/logout?client_id=c&logout_uri=${encodeURIComponent(`${original.origin}/logged-out`)}`
      );
    } finally {
      window.location = original as unknown as string & Location;
    }
  });
});
