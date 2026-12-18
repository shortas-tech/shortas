import Keycloak from 'keycloak-js';
import { keycloakClientId, keycloakRealm, keycloakUrl } from './runtimeEnv';

/** The admin app's own Keycloak client: its sessions are separate from the dashboard's. */
const keycloak = new Keycloak({ url: keycloakUrl(), realm: keycloakRealm(), clientId: keycloakClientId() });

export default keycloak;

/** The realm role that makes a system administrator. The API checks it too. */
export const ADMIN_ROLE = 'admin';

/** Signs in (the panel is useless signed out) and keeps the token fresh. */
export async function signIn(): Promise<void> {
  await keycloak.init({ onLoad: 'login-required', pkceMethod: 'S256', checkLoginIframe: false });
  setInterval(() => {
    keycloak.updateToken(70).catch(() => keycloak.login());
  }, 60_000);
}

export const isAdmin = (): boolean => keycloak.hasRealmRole(ADMIN_ROLE);

export const currentUser = () => ({
  id: keycloak.tokenParsed?.sub,
  email: keycloak.tokenParsed?.email as string | undefined,
  name: keycloak.tokenParsed?.name as string | undefined,
});

export async function token(): Promise<string | undefined> {
  if (!keycloak.authenticated) return undefined;
  await keycloak.updateToken(30).catch(() => undefined);
  return keycloak.token;
}

export const signOut = () => keycloak.logout({ redirectUri: window.location.origin });
