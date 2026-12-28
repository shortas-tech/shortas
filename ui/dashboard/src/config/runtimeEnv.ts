/**
 * Runtime config from env.js (injected by Docker entrypoint from Compose env).
 * Falls back to process.env (build-time) when not set at runtime.
 */
declare global {
  interface Window {
    __APP_ENV__?: {
      REACT_APP_ROUTE_IMAGES_BASE_URL?: string;
      REACT_APP_KEYCLOAK_URL?: string;
      REACT_APP_KEYCLOAK_CLIENT_ID?: string;
      REACT_APP_KEYCLOAK_REALM?: string;
      REACT_APP_AUTH_PROVIDER?: string;
      REACT_APP_AUTH_AUTHORITY?: string;
      REACT_APP_AUTH_CLIENT_ID?: string;
      REACT_APP_AUTH_COGNITO_DOMAIN?: string;
      REACT_APP_PROXY_API_URL?: string;
      REACT_APP_LANDING_URL?: string;
    };
  }
}

export type AuthProvider = 'keycloak' | 'cognito';

function getRuntimeEnv(key: keyof NonNullable<Window['__APP_ENV__']>): string {
  if (typeof window !== 'undefined' && window.__APP_ENV__?.[key] != null) {
    const v = window.__APP_ENV__[key];
    if (typeof v === 'string') return v;
  }
  const buildEnv = import.meta.env[key];
  return typeof buildEnv === 'string' ? buildEnv : '';
}

export const getRouteImagesBaseUrl = (): string =>
  getRuntimeEnv('REACT_APP_ROUTE_IMAGES_BASE_URL');

export const getKeycloakUrl = (): string =>
  getRuntimeEnv('REACT_APP_KEYCLOAK_URL') || 'http://localhost:8080';

export const getKeycloakClientId = (): string =>
  getRuntimeEnv('REACT_APP_KEYCLOAK_CLIENT_ID') || 'shortas-dashboard';

export const getKeycloakRealm = (): string =>
  getRuntimeEnv('REACT_APP_KEYCLOAK_REALM') || 'shortas-dev';

/** Who signs users in: `keycloak` unless the environment says `cognito`. */
export const getAuthProvider = (): AuthProvider =>
  getRuntimeEnv('REACT_APP_AUTH_PROVIDER').trim().toLowerCase() === 'cognito' ? 'cognito' : 'keycloak';

/** The issuer URL. Empty on Keycloak means the realm of the Keycloak settings. */
export const getAuthAuthority = (): string => getRuntimeEnv('REACT_APP_AUTH_AUTHORITY');

export const getAuthClientId = (): string =>
  getRuntimeEnv('REACT_APP_AUTH_CLIENT_ID') || getKeycloakClientId();

/** Cognito's managed login domain (`https://<prefix>.auth.<region>.amazoncognito.com`). */
export const getCognitoDomain = (): string => getRuntimeEnv('REACT_APP_AUTH_COGNITO_DOMAIN');

/**
 * The Keycloak account console of the dashboard's realm, or `null` on
 * Cognito, which has none.
 */
export const getAccountUrl = (): string | null =>
  getAuthProvider() === 'cognito'
    ? null
    : `${getKeycloakUrl().replace(/\/+$/, '')}/realms/${encodeURIComponent(getKeycloakRealm())}/account`;

/** A page of the landing site, or nothing when this environment has none. */
const landingPage = (path: string): string | undefined => {
  const url = getRuntimeEnv('REACT_APP_LANDING_URL').replace(/\/+$/, '');
  return url ? `${url}${path}` : undefined;
};

/** The published policies. */
export const getPolicyLinks = () => ({
  terms: landingPage('/terms/'),
  privacy: landingPage('/privacy/'),
  dpa: landingPage('/dpa/'),
});

export const getProxyApiUrl = (): string =>
  getRuntimeEnv('REACT_APP_PROXY_API_URL') || 'http://localhost:8090';
