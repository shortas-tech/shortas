/**
 * Sign-in through Keycloak or Cognito with one OpenID Connect client.
 *
 * The environment picks the provider (REACT_APP_AUTH_PROVIDER). Everything
 * else in the app goes through the functions here and does not know which
 * provider signed the user in.
 */
import { User, UserManager, UserManagerSettings } from 'oidc-client-ts';
import {
  getAuthAuthority,
  getAuthClientId,
  getAuthProvider,
  getCognitoDomain,
  getKeycloakRealm,
  getKeycloakUrl,
  AuthProvider,
} from './runtimeEnv';
import { debugError, debugLog } from '../utils/debug';

export type { AuthProvider };

export interface AuthSettings {
  provider: AuthProvider;
  /** The issuer: the Keycloak realm, or the Cognito user pool. */
  authority: string;
  clientId: string;
  /** Cognito only: the managed login domain, which serves `/logout`. */
  cognitoDomain: string;
}

export interface UserInfo {
  sub?: string;
  username?: string;
  email?: string;
  name?: string;
  roles: string[];
}

const trimSlash = (s: string) => s.replace(/\/+$/, '');

/** The provider settings from the runtime environment. */
export const authSettings = (): AuthSettings => {
  const provider = getAuthProvider();
  const authority =
    getAuthAuthority() ||
    (provider === 'keycloak'
      ? `${trimSlash(getKeycloakUrl())}/realms/${encodeURIComponent(getKeycloakRealm())}`
      : '');
  return { provider, authority: trimSlash(authority), clientId: getAuthClientId(), cognitoDomain: trimSlash(getCognitoDomain()) };
};

/** The OpenID Connect client settings for `settings`, served from `origin`. */
export const userManagerSettings = (settings: AuthSettings, origin: string): UserManagerSettings => ({
  authority: settings.authority,
  client_id: settings.clientId,
  redirect_uri: `${origin}/callback`,
  post_logout_redirect_uri: `${origin}/logged-out`,
  response_type: 'code',
  scope: 'openid email profile',
  // Renewal uses the refresh token (Cognito has no silent iframe flow).
  automaticSilentRenew: false,
  loadUserInfo: false,
});

/** Where signing out sends the browser on Cognito, which publishes no end-session endpoint. */
export const cognitoLogoutUrl = (settings: AuthSettings, origin: string): string =>
  `${settings.cognitoDomain}/logout?client_id=${encodeURIComponent(settings.clientId)}` +
  `&logout_uri=${encodeURIComponent(`${origin}/logged-out`)}`;

/** The claims of a JWT, without checking it: the API does that. */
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

/**
 * Who the user is. Names and email come from the ID token, and from the
 * access token when Keycloak put them there; roles come from the access
 * token, where each provider puts them: `realm_access.roles` on Keycloak,
 * `cognito:groups` on Cognito.
 */
export const userInfoOf = (
  provider: AuthProvider,
  user: { profile?: Record<string, unknown>; access_token?: string } | null
): UserInfo => {
  if (!user) return { roles: [] };
  const access = decodeJwt(user.access_token);
  const profile = (user.profile ?? {}) as Record<string, any>;
  const roles: string[] =
    provider === 'cognito' ? access['cognito:groups'] ?? profile['cognito:groups'] ?? [] : access.realm_access?.roles ?? [];
  const sub = profile.sub ?? access.sub;
  const username = profile.preferred_username ?? profile['cognito:username'] ?? access.preferred_username ?? access.username;
  return {
    sub,
    // Where people sign in with their email, Cognito's username is their ID.
    username: username === sub ? undefined : username,
    email: profile.email ?? access.email,
    name: profile.name ?? access.name,
    roles,
  };
};

// ── The signed-in session ──

let manager: UserManager | null = null;
let currentUser: User | null = null;
let initialization: Promise<boolean> | null = null;
let initialized = false;

const settings = () => authSettings();

const getManager = (): UserManager => {
  if (!manager) {
    const s = settings();
    debugLog('Creating OIDC client', { provider: s.provider, authority: s.authority, clientId: s.clientId });
    manager = new UserManager(userManagerSettings(s, window.location.origin));
  }
  return manager;
};

/** Keycloak's single sign-on check runs once per tab, as `check-sso` did. */
const SSO_CHECKED = 'auth.ssoChecked';

const isCallback = () => window.location.pathname === '/callback' && new URLSearchParams(window.location.search).has('state');

/** Leave the callback URL for the page the user was going to. */
const leaveCallback = (target: unknown) => {
  const fallback = `${window.location.origin}/dashboard`;
  const url = typeof target === 'string' && target.startsWith(window.location.origin) ? target : fallback;
  window.history.replaceState({}, document.title, url.slice(window.location.origin.length) || '/');
};

/**
 * Start the session: finish a sign-in that just came back, restore one from
 * this tab, or (on Keycloak) quietly check for a single sign-on session.
 * With `required`, a visitor who is not signed in is sent to sign in.
 */
export const initAuth = (required = false): Promise<boolean> => {
  if (initialized) return Promise.resolve(isAuthenticated());
  if (initialization) return initialization;

  initialization = (async () => {
    const um = getManager();
    if (isCallback()) {
      try {
        currentUser = await um.signinRedirectCallback();
        leaveCallback(currentUser.state);
      } catch (error) {
        // `login_required` after the silent Keycloak check: not signed in.
        debugLog('Sign-in callback did not sign in', error);
        currentUser = null;
        leaveCallback(undefined);
      }
    } else {
      currentUser = await um.getUser();
      if (currentUser?.expired) {
        currentUser = await um.signinSilent().catch(() => null);
      }
    }

    if (!currentUser) {
      if (required) {
        await login();
        return false;
      }
      if (settings().provider === 'keycloak' && !sessionStorage.getItem(SSO_CHECKED)) {
        sessionStorage.setItem(SSO_CHECKED, '1');
        try {
          await um.signinRedirect({ prompt: 'none', state: window.location.href });
        } catch (error) {
          // The check never ran, so trying again has to repeat it.
          sessionStorage.removeItem(SSO_CHECKED);
          throw error;
        }
        return false;
      }
    }
    initialized = true;
    return isAuthenticated();
  })().catch((error) => {
    debugError('Authentication failed to start', error);
    initialization = null;
    const s = settings();
    throw new Error(`Sign-in is not available: ${s.provider} at ${s.authority || '(no authority configured)'} could not be reached or is misconfigured.`);
  });
  return initialization;
};

/** Send the user to sign in, coming back to `returnTo` (the dashboard by default). */
export const login = (returnTo?: string): Promise<void> => {
  sessionStorage.removeItem(SSO_CHECKED);
  return getManager().signinRedirect({ state: returnTo ?? `${window.location.origin}/dashboard` });
};

/** End the session here and with the provider, then show the signed-out page. */
export const logout = async (): Promise<void> => {
  const s = settings();
  const um = getManager();
  sessionStorage.setItem(SSO_CHECKED, '1');
  if (s.provider === 'cognito') {
    await um.removeUser();
    currentUser = null;
    window.location.assign(cognitoLogoutUrl(s, window.location.origin));
    return;
  }
  const idToken = currentUser?.id_token;
  await um.removeUser();
  currentUser = null;
  await um.signoutRedirect({ id_token_hint: idToken });
};

/** The access token to send to the API, if signed in. */
export const getToken = (): string | undefined => (currentUser && !currentUser.expired ? currentUser.access_token : undefined);

/** Renew the tokens when they expire within `minValidity` seconds. Resolves to whether they were renewed. */
export const updateToken = async (minValidity = 30): Promise<boolean> => {
  if (!currentUser) throw new Error('Not signed in');
  if ((currentUser.expires_in ?? 0) > minValidity) return false;
  const renewed = await getManager().signinSilent();
  if (!renewed) throw new Error('Token renewal failed');
  currentUser = renewed;
  return true;
};

export const isAuthenticated = (): boolean => !!currentUser && !currentUser.expired;

export const isInitialized = (): boolean => initialized;

export const getUserInfo = (): UserInfo => userInfoOf(settings().provider, currentUser);

export const hasRole = (role: string): boolean => getUserInfo().roles.includes(role);

export const getProvider = (): AuthProvider => settings().provider;

/** For tests: forget the session and settings. */
export const resetAuthForTests = () => {
  manager = null;
  currentUser = null;
  initialization = null;
  initialized = false;
};
