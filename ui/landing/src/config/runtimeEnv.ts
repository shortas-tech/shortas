/**
 * Runtime config from env.js (injected by Docker entrypoint from Compose env).
 * Falls back to import.meta.env (build-time) when not set at runtime.
 */
declare global {
  interface Window {
    __APP_ENV__?: {
      REACT_APP_DASHBOARD_URL?: string;
      REACT_APP_SALES_EMAIL?: string;
      REACT_APP_DOCS_URL?: string;
    };
  }
}

function getRuntimeEnv(key: keyof NonNullable<Window['__APP_ENV__']>): string {
  if (typeof window !== 'undefined' && window.__APP_ENV__?.[key] != null) {
    const v = window.__APP_ENV__[key];
    if (typeof v === 'string') return v;
  }
  const buildEnv = import.meta.env[key];
  return typeof buildEnv === 'string' ? buildEnv : '';
}

export const getDashboardUrl = (): string =>
  getRuntimeEnv('REACT_APP_DASHBOARD_URL') || 'http://localhost:3000';

/** The customer guide, without a slash at the end. Empty when this environment has none. */
export const getDocsUrl = (): string => getRuntimeEnv('REACT_APP_DOCS_URL').replace(/\/+$/, '');

export const DEFAULT_SALES_EMAIL = 'sales@shortas.com';

export const getSalesEmail = (): string =>
  getRuntimeEnv('REACT_APP_SALES_EMAIL') || DEFAULT_SALES_EMAIL;
