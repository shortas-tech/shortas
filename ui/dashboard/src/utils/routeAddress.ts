export interface RouteAddress {
  domain: string;
  path: string;
  /** The address as shown, e.g. sho.rt/abc. Empty when the route is unknown. */
  full: string;
}

/** A route's address without a scheme. Either part can be missing. */
export const routeAddress = (domain?: string | null, path?: string | null): RouteAddress => {
  const host = domain ?? '';
  const rest = (path ?? '').replace(/^\/+/, '');
  return { domain: host, path: rest, full: host && rest ? `${host}/${rest}` : host || rest };
};

/** The parts of a path between which it can wrap, each with its slash. */
export const pathSegments = (path: string): string[] => path.match(/[^/]*\/|[^/]+$/g) ?? [];
