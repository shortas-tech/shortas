/**
 * Runtime config from env.js (written by the container's entrypoint from the
 * Compose environment), falling back to REACT_APP_* build variables.
 */
type EnvKey =
  | 'REACT_APP_KEYCLOAK_URL'
  | 'REACT_APP_KEYCLOAK_CLIENT_ID'
  | 'REACT_APP_KEYCLOAK_REALM'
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
  return process.env[key] || '';
}

export const keycloakUrl = (): string => env('REACT_APP_KEYCLOAK_URL') || 'http://localhost:8080';
export const keycloakClientId = (): string => env('REACT_APP_KEYCLOAK_CLIENT_ID') || 'shortas-admin';
export const keycloakRealm = (): string => env('REACT_APP_KEYCLOAK_REALM') || 'shortas-dev';
export const apiUrl = (): string => `${(env('REACT_APP_PROXY_API_URL') || 'http://localhost:8090').replace(/\/+$/, '')}/api/v1`;
export const dashboardUrl = (): string => (env('REACT_APP_DASHBOARD_URL') || 'http://localhost:3000').replace(/\/+$/, '');
