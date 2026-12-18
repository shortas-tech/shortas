// keycloak-js publishes its types only through package.json `exports`, which
// this TypeScript's `node` resolution ignores: point at them directly.
declare module 'keycloak-js' {
  import Keycloak from 'keycloak-js/lib/keycloak';
  export default Keycloak;
}
