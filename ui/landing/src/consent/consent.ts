/**
 * The visitor's choice about analytics, kept in their browser. Raise `VERSION`
 * when the purpose or who receives the data changes: everyone is asked again.
 */
import { useSyncExternalStore } from 'react';
import { getMeasurementId } from '../config/runtimeEnv';
import { startAnalytics, stopAnalytics } from './analytics';

export const STORAGE_KEY = 'shortas.consent';
export const SETTINGS_HASH = '#cookie-settings';
const VERSION = 1;
const MONTHS = 6;

interface Choice {
  version: number;
  analytics: boolean;
  /** When it was made, in milliseconds. */
  at: number;
}

interface State {
  /** This environment uses analytics, so there is something to choose. */
  enabled: boolean;
  /** `null` until the visitor chooses. */
  accepted: boolean | null;
  /** The visitor asked for the settings. */
  settingsOpen: boolean;
}

let state: State = { enabled: false, accepted: null, settingsOpen: false };
const listeners = new Set<() => void>();

const update = (change: Partial<State>) => {
  state = { ...state, ...change };
  listeners.forEach((listener) => listener());
};

const endOf = (choice: Choice): number => {
  const end = new Date(choice.at);
  end.setMonth(end.getMonth() + MONTHS);
  return end.getTime();
};

/** The stored choice if it still counts. Anything else is no choice. */
const read = (): Choice | null => {
  try {
    const choice = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null') as Choice | null;
    const valid =
      choice?.version === VERSION &&
      typeof choice.analytics === 'boolean' &&
      typeof choice.at === 'number' &&
      choice.at <= Date.now() &&
      Date.now() < endOf(choice);
    return valid ? choice : null;
  } catch {
    return null;
  }
};

const apply = (choice: Choice | null) => {
  if (choice?.analytics) startAnalytics(getMeasurementId(), Math.floor((endOf(choice) - Date.now()) / 1000));
  else stopAnalytics();
  update({ accepted: choice?.analytics ?? null });
};

/** Applies an earlier choice. Call once, before the page is shown. */
export const initConsent = (): (() => void) => {
  update({ enabled: getMeasurementId() !== '', accepted: null, settingsOpen: false });
  if (!state.enabled) {
    // Analytics may have been turned off since the last visit.
    stopAnalytics();
    return () => {};
  }
  apply(read());

  const onHash = () => { if (window.location.hash === SETTINGS_HASH) openSettings(); };
  // The choice was changed in another tab.
  const onStorage = (event: StorageEvent) => { if (event.key === STORAGE_KEY || event.key === null) apply(read()); };
  onHash();
  window.addEventListener('hashchange', onHash);
  window.addEventListener('storage', onStorage);
  return () => {
    window.removeEventListener('hashchange', onHash);
    window.removeEventListener('storage', onStorage);
  };
};

export const choose = (analytics: boolean) => {
  const choice = { version: VERSION, analytics, at: Date.now() };
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(choice));
  } catch {
    // Not stored: it counts until the visitor leaves the page.
  }
  apply(choice);
  closeSettings();
};

export const openSettings = () => update({ settingsOpen: true });

export const closeSettings = () => {
  // So that a reload doesn't open them again, and the same link does.
  if (window.location.hash === SETTINGS_HASH) {
    window.history.replaceState(null, '', window.location.pathname + window.location.search);
  }
  update({ settingsOpen: false });
};

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
};

export const useConsent = (): State => useSyncExternalStore(subscribe, () => state);
