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
let initialization: Promise<boolean | null> | null = null;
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

/** What travels with a request to the provider and comes back to `/callback`. */
interface SignInState {
  /** The address to go to afterwards. */
  returnTo: string;
  /** For a quiet check: what to do if there is no session. */
  noSession?: 'sign-up' | 'show-page';
}

/** Answers to a quiet check: no session, or one that needs something from the user. */
const NO_SESSION = 'login_required';
const NEEDS_USER = ['interaction_required', 'consent_required', 'account_selection_required'];

const isCallback = () => {
  const params = new URLSearchParams(window.location.search);
  return window.location.pathname === '/callback' && (params.has('state') || params.has('error'));
};

/** Addresses that only lead somewhere else, so nobody returns to them. */
const PASSING = ['/', '/signup', '/logged-out', '/callback'];

/** `target` if it is a page of the dashboard to return to, else the main page. */
const returnAddress = (target: unknown): string => {
  const { origin } = window.location;
  if (typeof target === 'string' && target.startsWith(`${origin}/`) && !PASSING.includes(new URL(target).pathname)) {
    return target;
  }
  return `${origin}/dashboard`;
};

/** Leave the callback URL for the page the user was going to. */
const leaveCallback = (state: unknown) => {
  const url = returnAddress((state as SignInState | undefined)?.returnTo);
  window.history.replaceState({}, document.title, url.slice(window.location.origin.length));
};

// Automatic redirects replace the history entry: going back would otherwise
// open the dashboard, which would lead to the provider again.
const AUTOMATIC = { redirectMethod: 'replace' } as const;

/** Ask the provider for a session without showing anything. */
const checkQuietly = (noSession: SignInState['noSession']) =>
  getManager().signinRedirect({
    prompt: 'none',
    state: { returnTo: returnAddress(window.location.href), noSession },
    ...AUTOMATIC,
  });

const signInNow = (returnTo: string) => getManager().signinRedirect({ state: { returnTo: returnAddress(returnTo) }, ...AUTOMATIC });

/** Open the provider's register form. */
const signUpNow = () => {
  const s = settings();
  const request = { state: { returnTo: returnAddress(undefined) }, ...AUTOMATIC };
  if (s.provider !== 'cognito') return getManager().signinRedirect({ ...request, prompt: 'create' });
  // Cognito's form takes the sign-in request at an address of its own.
  const signUp = new UserManager({
    ...userManagerSettings(s, window.location.origin),
    metadataSeed: { authorization_endpoint: `${s.cognitoDomain}/signup` },
  });
  return signUp.signinRedirect(request);
};

/**
 * Finish the attempt that just came back to `/callback`. Resolves to whether
 * the browser is leaving for the provider again, which only an unanswered
 * quiet check does: a failed attempt throws, so it can't go round in circles.
 */
const finishCallback = async (): Promise<boolean> => {
  try {
    currentUser = await getManager().signinRedirectCallback();
    leaveCallback(currentUser.state);
    return false;
  } catch (error) {
    const { error: code, state } = (error ?? {}) as { error?: string; state?: SignInState };
    leaveCallback(state);
    if (state?.noSession && code === NO_SESSION) {
      if (state.noSession === 'show-page') return false;
      await signUpNow();
      return true;
    }
    if (state?.noSession && code && NEEDS_USER.includes(code)) {
      if (state.noSession === 'show-page') return false;
      await signInNow(state.returnTo);
      return true;
    }
    throw error;
  }
};

/**
 * Start the session: finish an attempt that just came back, restore the
 * session of this tab, or go to the provider, depending on the address.
 * Resolves to whether the user is signed in, or to `null` while the browser is
 * leaving for the provider.
 */
export const initAuth = (): Promise<boolean | null> => {
  if (initialized) return Promise.resolve(isAuthenticated());
  if (initialization) return initialization;

  initialization = (async () => {
    const { pathname, href } = window.location;
    if (isCallback()) {
      if (await finishCallback()) return null;
    } else if (pathname !== '/logged-out') {
      const um = getManager();
      currentUser = await um.getUser();
      if (currentUser?.expired) {
        currentUser = await um.signinSilent().catch(() => null);
      }
      if (!currentUser) {
        if (pathname === '/signup') await checkQuietly('sign-up');
        else if (pathname.startsWith('/invite/')) await checkQuietly('show-page');
        else await signInNow(href);
        return null;
      }
    }
    initialized = true;
    return isAuthenticated();
  })().catch((error) => {
    debugError('Authentication failed to start', error);
    initialization = null;
    const s = settings();
    const reason = error instanceof Error ? error.message : String(error);
    throw new Error(`Sign-in is not available: ${s.provider} at ${s.authority || '(no authority configured)'} could not be reached, is misconfigured or refused the attempt (${reason}).`);
  });
  return initialization;
};

/** Send the user to sign in, coming back to `returnTo` (the dashboard by default). */
export const login = (returnTo?: string): Promise<void> =>
  getManager().signinRedirect({ state: { returnTo: returnAddress(returnTo) } });

/** End the session here and with the provider, then show the signed-out page. */
export const logout = async (): Promise<void> => {
  const s = settings();
  const um = getManager();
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
