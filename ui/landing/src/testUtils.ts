import { act } from '@testing-library/react';

/** Gives jsdom a matchMedia. Returns functions to change the width and to clean up. */
export const mockNarrow = (initial: boolean) => {
  let matches = initial;
  const listeners = new Set<() => void>();
  window.matchMedia = (() => ({
    get matches() {
      return matches;
    },
    addEventListener: (_: string, listener: () => void) => listeners.add(listener),
    removeEventListener: (_: string, listener: () => void) => listeners.delete(listener),
  })) as unknown as typeof window.matchMedia;

  return {
    setNarrow: (next: boolean) =>
      act(() => {
        matches = next;
        listeners.forEach((listener) => listener());
      }),
    restore: () => {
      delete (window as Partial<Window>).matchMedia;
    },
  };
};
