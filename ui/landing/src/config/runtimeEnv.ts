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
      REACT_APP_GA_MEASUREMENT_ID?: string;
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

/** Opens the register form, or the dashboard for someone who is signed in. */
export const getSignUpUrl = (): string => `${getDashboardUrl().replace(/\/+$/, '')}/signup`;

/** The customer guide, without a slash at the end. Empty when this environment has none. */
export const getDocsUrl = (): string => getRuntimeEnv('REACT_APP_DOCS_URL').replace(/\/+$/, '');

/** What the example files have instead of an ID. */
const MEASUREMENT_ID_TEMPLATE = 'G-XXXXXXXXXX';

/** The Google Analytics measurement ID. Empty, which turns analytics off, if it isn't one. */
export const getMeasurementId = (): string => {
  const id = getRuntimeEnv('REACT_APP_GA_MEASUREMENT_ID').trim();
  return /^G-[A-Z0-9]+$/.test(id) && id !== MEASUREMENT_ID_TEMPLATE ? id : '';
};

export const DEFAULT_SALES_EMAIL = 'sales@shortas.com';

export const getSalesEmail = (): string =>
  getRuntimeEnv('REACT_APP_SALES_EMAIL') || DEFAULT_SALES_EMAIL;
