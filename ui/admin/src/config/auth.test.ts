export {}; // a module, for --isolatedModules

const mockManager = {
  getUser: vi.fn(),
  signinRedirect: vi.fn(),
  signinRedirectCallback: vi.fn(),
  signinSilent: vi.fn(),
  signoutRedirect: vi.fn(),
  removeUser: vi.fn(),
};
// A plain constructor: mockReset clears vi.fn implementations between tests.
vi.mock('oidc-client-ts', () => ({
  UserManager: function UserManager() {
    return mockManager;
  },
}));

const jwt = (claims: object) => `h.${btoa(JSON.stringify(claims)).replace(/=+$/, '')}.s`;
const session = (claims: object, over: Record<string, unknown> = {}) => ({
  access_token: jwt(claims),
  id_token: 'id-token',
  profile: { sub: 'a1', email: 'root@example.com', name: 'Root' },
  expired: false,
  expires_in: 300,
  ...over,
});

const env = (vars: Record<string, string>) => {
  window.__APP_ENV__ = vars;
};
const cognito = {
  REACT_APP_AUTH_PROVIDER: 'cognito',
  REACT_APP_AUTH_AUTHORITY: 'https://cognito-idp.eu-west-1.amazonaws.com/eu-west-1_abc',
  REACT_APP_AUTH_CLIENT_ID: 'admin123',
  REACT_APP_AUTH_COGNITO_DOMAIN: 'https://login.example',
};

async function freshAuth(): Promise<typeof import('./auth')> {
  vi.resetModules();
  return import('./auth');
}

beforeEach(() => {
  vi.useFakeTimers();
  window.history.replaceState({}, '', '/users');
  env({});
  mockManager.signinRedirect.mockResolvedValue(undefined);
  mockManager.removeUser.mockResolvedValue(undefined);
  mockManager.signoutRedirect.mockResolvedValue(undefined);
});

afterEach(() => {
  vi.useRealTimers();
});

describe('settings', () => {
  it('keeps working from the old Keycloak variables alone, with the panel’s own client', async () => {
    env({ REACT_APP_KEYCLOAK_URL: 'https://auth.shortas.work', REACT_APP_KEYCLOAK_REALM: 'shortas', REACT_APP_AUTH_PROVIDER: '' });
    expect((await freshAuth()).authSettings()).toEqual({
      provider: 'keycloak',
      authority: 'https://auth.shortas.work/realms/shortas',
      clientId: 'shortas-admin',
      cognitoDomain: '',
    });
  });

  it('reads the Cognito pool and the panel’s app client', async () => {
    env(cognito);
    expect((await freshAuth()).authSettings()).toEqual({
      provider: 'cognito',
      authority: 'https://cognito-idp.eu-west-1.amazonaws.com/eu-west-1_abc',
      clientId: 'admin123',
      cognitoDomain: 'https://login.example',
    });
  });

  it('builds the Cognito logout URL back to the panel', async () => {
    const { authSettings, cognitoLogoutUrl } = await freshAuth();
    env(cognito);
    expect(cognitoLogoutUrl(authSettings(), 'https://admin.shortas.com')).toBe(
      'https://login.example/logout?client_id=admin123&logout_uri=https%3A%2F%2Fadmin.shortas.com%2F'
    );
  });
});

describe('who is an administrator', () => {
  it('is the realm role admin on Keycloak, and only that', async () => {
    mockManager.getUser.mockResolvedValue(session({ realm_access: { roles: ['admin'] } }));
    const auth = await freshAuth();
    await auth.signIn();
    expect(auth.isAdmin()).toBe(true);
    expect(auth.rolesOf('keycloak', jwt({ 'cognito:groups': ['admin'] }))).toEqual([]);
  });

  it('is the group admin on Cognito, and only that', async () => {
    env(cognito);
    mockManager.getUser.mockResolvedValue(session({ 'cognito:groups': ['admin'] }));
    const auth = await freshAuth();
    await auth.signIn();
    expect(auth.isAdmin()).toBe(true);
    expect(auth.rolesOf('cognito', jwt({ realm_access: { roles: ['admin'] } }))).toEqual([]);
    expect(auth.rolesOf('cognito', jwt({ 'cognito:groups': ['user'] }))).toEqual(['user']);
  });

  it('names the signed-in user from the ID token', async () => {
    mockManager.getUser.mockResolvedValue(session({}));
    const auth = await freshAuth();
    await auth.signIn();
    expect(auth.currentUser()).toEqual({ id: 'a1', email: 'root@example.com', name: 'Root' });
  });
});

describe('signing in and out', () => {
  it('sends a visitor who is not signed in to sign in, coming back to the same page', async () => {
    mockManager.getUser.mockResolvedValue(null);
    const auth = await freshAuth();
    void auth.signIn(); // never settles: the browser leaves for the sign-in page
    for (let i = 0; i < 10; i++) await Promise.resolve();
    expect(mockManager.signinRedirect).toHaveBeenCalledWith({ state: '/users' });
  });

  it('finishes the sign-in that came back and opens the page the administrator wanted', async () => {
    window.history.replaceState({}, '', '/callback?code=c&state=s');
    mockManager.signinRedirectCallback.mockResolvedValue(session({ realm_access: { roles: ['admin'] } }, { state: '/routes?status=admin' }));
    const auth = await freshAuth();
    await auth.signIn();
    expect(window.location.pathname + window.location.search).toBe('/routes?status=admin');
    await expect(auth.token()).resolves.toBe(jwt({ realm_access: { roles: ['admin'] } }));
  });

  it('signs out of Keycloak through its end-session endpoint', async () => {
    mockManager.getUser.mockResolvedValue(session({}));
    const auth = await freshAuth();
    await auth.signIn();
    await auth.signOut();
    expect(mockManager.signoutRedirect).toHaveBeenCalledWith({ id_token_hint: 'id-token' });
    await expect(auth.token()).resolves.toBeUndefined();
  });

  it('signs out of Cognito through its logout endpoint', async () => {
    env(cognito);
    mockManager.getUser.mockResolvedValue(session({}));
    const assign = vi.fn();
    const original = window.location;
    // @ts-expect-error - jsdom location isn't directly reassignable
    delete window.location;
    window.location = { ...original, assign } as unknown as string & Location;
    try {
      const auth = await freshAuth();
      await auth.signIn();
      await auth.signOut();
      expect(mockManager.signoutRedirect).not.toHaveBeenCalled();
      expect(assign).toHaveBeenCalledWith(
        `https://login.example/logout?client_id=admin123&logout_uri=${encodeURIComponent(`${original.origin}/`)}`
      );
    } finally {
      window.location = original as unknown as string & Location;
    }
  });
});
