/**
 * Runtime config from env.js (written by the container's entrypoint from the
 * Compose environment), falling back to REACT_APP_* build variables.
 */
type EnvKey =
  | 'REACT_APP_KEYCLOAK_URL'
  | 'REACT_APP_KEYCLOAK_CLIENT_ID'
  | 'REACT_APP_KEYCLOAK_REALM'
  | 'REACT_APP_AUTH_PROVIDER'
  | 'REACT_APP_AUTH_AUTHORITY'
  | 'REACT_APP_AUTH_CLIENT_ID'
  | 'REACT_APP_AUTH_COGNITO_DOMAIN'
  | 'REACT_APP_PROXY_API_URL'
  | 'REACT_APP_DASHBOARD_URL';

declare global {
  interface Window {
    __APP_ENV__?: Partial<Record<EnvKey, string>>;
  }
}

function env(key: EnvKey): string {
  const runtime = typeof window !== 'undefined' ? window.__APP_ENV__?.[key] : undefined;
  if (runtime) return runtime;
  return import.meta.env[key] || '';
}

export const keycloakUrl = (): string => env('REACT_APP_KEYCLOAK_URL') || 'http://localhost:8080';
export const keycloakClientId = (): string => env('REACT_APP_KEYCLOAK_CLIENT_ID') || 'shortas-admin';
export const keycloakRealm = (): string => env('REACT_APP_KEYCLOAK_REALM') || 'shortas-dev';

export type AuthProvider = 'keycloak' | 'cognito';
/** Who signs administrators in: `keycloak` unless the environment says `cognito`. */
export const authProvider = (): AuthProvider =>
  env('REACT_APP_AUTH_PROVIDER').trim().toLowerCase() === 'cognito' ? 'cognito' : 'keycloak';
/** The issuer URL. Empty on Keycloak means the realm of the Keycloak settings. */
export const authAuthority = (): string => env('REACT_APP_AUTH_AUTHORITY');
export const authClientId = (): string => env('REACT_APP_AUTH_CLIENT_ID') || keycloakClientId();
/** Cognito's managed login domain, which serves `/logout`. */
export const cognitoDomain = (): string => env('REACT_APP_AUTH_COGNITO_DOMAIN');
export const apiUrl = (): string => `${(env('REACT_APP_PROXY_API_URL') || 'http://localhost:8090').replace(/\/+$/, '')}/api/v1`;
export const dashboardUrl = (): string => (env('REACT_APP_DASHBOARD_URL') || 'http://localhost:3000').replace(/\/+$/, '');
