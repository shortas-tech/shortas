/**
 * Sign-in to the admin panel through Keycloak or Cognito with one OpenID
 * Connect client. The panel's app client is its own, so its sessions are
 * separate from the dashboard's.
 */
import { User, UserManager, UserManagerSettings } from 'oidc-client-ts';
import { AuthProvider, authAuthority, authClientId, authProvider, cognitoDomain, keycloakRealm, keycloakUrl } from './runtimeEnv';

/** The role that makes a system administrator: the Keycloak realm role or the Cognito group. The API checks it too. */
export const ADMIN_ROLE = 'admin';

export interface AuthSettings {
  provider: AuthProvider;
  authority: string;
  clientId: string;
  cognitoDomain: string;
}

const trimSlash = (s: string) => s.replace(/\/+$/, '');

export const authSettings = (): AuthSettings => {
  const provider = authProvider();
  const authority =
    authAuthority() ||
    (provider === 'keycloak' ? `${trimSlash(keycloakUrl())}/realms/${encodeURIComponent(keycloakRealm())}` : '');
  return { provider, authority: trimSlash(authority), clientId: authClientId(), cognitoDomain: trimSlash(cognitoDomain()) };
};

export const userManagerSettings = (s: AuthSettings, origin: string): UserManagerSettings => ({
  authority: s.authority,
  client_id: s.clientId,
  redirect_uri: `${origin}/callback`,
  post_logout_redirect_uri: `${origin}/`,
  response_type: 'code',
  scope: 'openid email profile',
  automaticSilentRenew: false,
  loadUserInfo: false,
});

/** Cognito publishes no end-session endpoint: this is its logout URL. */
export const cognitoLogoutUrl = (s: AuthSettings, origin: string): string =>
  `${s.cognitoDomain}/logout?client_id=${encodeURIComponent(s.clientId)}&logout_uri=${encodeURIComponent(`${origin}/`)}`;

export const decodeJwt = (token: string | undefined): Record<string, any> => {
  if (!token) return {};
  try {
    const payload = token.split('.')[1].replace(/-/g, '+').replace(/_/g, '/');
    const json = decodeURIComponent(
      atob(payload)
        .split('')
        .map((c) => '%' + c.charCodeAt(0).toString(16).padStart(2, '0'))
        .join('')
    );
    return JSON.parse(json);
  } catch {
    return {};
  }
};

/** The roles in the access token, where each provider puts them. */
export const rolesOf = (provider: AuthProvider, accessToken: string | undefined): string[] => {
  const claims = decodeJwt(accessToken);
  const roles = provider === 'cognito' ? claims['cognito:groups'] : claims.realm_access?.roles;
  return Array.isArray(roles) ? roles : [];
};

let manager: UserManager | null = null;
let user: User | null = null;
let renewal: ReturnType<typeof setInterval> | null = null;

const getManager = (): UserManager => {
  manager ??= new UserManager(userManagerSettings(authSettings(), window.location.origin));
  return manager;
};

const isCallback = () => window.location.pathname === '/callback' && new URLSearchParams(window.location.search).has('state');

/** Signs in (the panel is useless signed out) and keeps the token fresh. */
export async function signIn(): Promise<void> {
  const um = getManager();
  if (isCallback()) {
    user = await um.signinRedirectCallback();
    const target = typeof user.state === 'string' && user.state.startsWith('/') ? user.state : '/';
    window.history.replaceState({}, document.title, target);
  } else {
    user = await um.getUser();
    if (user?.expired) user = await um.signinSilent().catch(() => null);
  }
  if (!user) {
    await um.signinRedirect({ state: window.location.pathname + window.location.search });
    // The browser is leaving for the sign-in page.
    return new Promise(() => {});
  }
  renewal ??= setInterval(() => {
    renew(70).catch(() => um.signinRedirect({ state: window.location.pathname + window.location.search }));
  }, 60_000);
}

async function renew(minValidity: number): Promise<void> {
  if (user && (user.expires_in ?? 0) <= minValidity) {
    const renewed = await getManager().signinSilent();
    if (!renewed) throw new Error('Token renewal failed');
    user = renewed;
  }
}

export const isAdmin = (): boolean => rolesOf(authSettings().provider, user?.access_token).includes(ADMIN_ROLE);

export const currentUser = () => {
  const profile = (user?.profile ?? {}) as Record<string, unknown>;
  const access = decodeJwt(user?.access_token);
  return {
    id: (profile.sub ?? access.sub) as string | undefined,
    email: (profile.email ?? access.email) as string | undefined,
    name: (profile.name ?? access.name) as string | undefined,
  };
};

/** The access token for the API, renewed first when it is about to expire. */
export async function token(): Promise<string | undefined> {
  if (!user) return undefined;
  await renew(30).catch(() => undefined);
  return user.expired ? undefined : user.access_token;
}

export async function signOut(): Promise<void> {
  const s = authSettings();
  const um = getManager();
  const idToken = user?.id_token;
  await um.removeUser();
  user = null;
  if (s.provider === 'cognito') {
    window.location.assign(cognitoLogoutUrl(s, window.location.origin));
    return;
  }
  await um.signoutRedirect({ id_token_hint: idToken });
}

/** For tests: forget the session. */
export const resetAuthForTests = () => {
  manager = null;
  user = null;
  if (renewal) clearInterval(renewal);
  renewal = null;
};
