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
vi.mock('oidc-client-ts', () => ({
  UserManager: function UserManager() {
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
  it('finishes a sign-in that came back and goes on to where the user was going', async () => {
    window.history.replaceState({}, '', '/callback?code=c&state=s');
    mockManager.signinRedirectCallback.mockResolvedValue(user({ state: `${window.location.origin}/routes` }));
    const auth = await freshAuth();
    await expect(auth.initAuth()).resolves.toBe(true);
    expect(window.location.pathname).toBe('/routes');
    expect(auth.getToken()).toBe(user().access_token);
    expect(auth.hasRole('admin')).toBe(true);
  });

  it('restores the session of this tab', async () => {
    mockManager.getUser.mockResolvedValue(user());
    const auth = await freshAuth();
    await expect(auth.initAuth()).resolves.toBe(true);
    expect(mockManager.signinRedirect).not.toHaveBeenCalled();
  });

  it('checks Keycloak single sign-on once per tab, like check-sso', async () => {
    mockManager.getUser.mockResolvedValue(null);
    await (await freshAuth()).initAuth();
    expect(mockManager.signinRedirect).toHaveBeenCalledWith(expect.objectContaining({ prompt: 'none' }));

    mockManager.signinRedirect.mockClear();
    await expect((await freshAuth()).initAuth()).resolves.toBe(false);
    expect(mockManager.signinRedirect).not.toHaveBeenCalled();
  });

  it('repeats the single sign-on check after one that could not reach Keycloak', async () => {
    mockManager.getUser.mockResolvedValue(null);
    mockManager.signinRedirect.mockRejectedValueOnce(new Error('Failed to fetch'));
    await expect((await freshAuth()).initAuth()).rejects.toThrow(/Sign-in is not available/);

    mockManager.signinRedirect.mockClear();
    await (await freshAuth()).initAuth();
    expect(mockManager.signinRedirect).toHaveBeenCalledWith(expect.objectContaining({ prompt: 'none' }));
  });

  it('treats a silent check that found no session as signed out', async () => {
    window.history.replaceState({}, '', '/callback?error=login_required&state=s');
    mockManager.signinRedirectCallback.mockRejectedValue(new Error('login_required'));
    sessionStorage.setItem('auth.ssoChecked', '1');
    const auth = await freshAuth();
    await expect(auth.initAuth()).resolves.toBe(false);
    expect(window.location.pathname).toBe('/dashboard');
    expect(mockManager.signinRedirect).not.toHaveBeenCalled();
  });

  it('shows the signed-out state on Cognito without a silent check', async () => {
    env({ REACT_APP_AUTH_PROVIDER: 'cognito', REACT_APP_AUTH_AUTHORITY: 'https://pool', REACT_APP_AUTH_CLIENT_ID: 'c' });
    mockManager.getUser.mockResolvedValue(null);
    await expect((await freshAuth()).initAuth()).resolves.toBe(false);
    expect(mockManager.signinRedirect).not.toHaveBeenCalled();
  });

  it('sends the visitor to sign in when sign-in is required', async () => {
    mockManager.getUser.mockResolvedValue(null);
    await expect((await freshAuth()).initAuth(true)).resolves.toBe(false);
    expect(mockManager.signinRedirect).toHaveBeenCalledWith({ state: `${window.location.origin}/dashboard` });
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
