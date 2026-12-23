import { useSyncExternalStore } from 'react';

const QUERY = '(max-width: 767px)';

const query = () => (typeof window.matchMedia === 'function' ? window.matchMedia(QUERY) : null);

const subscribe = (onChange: () => void) => {
  const list = query();
  list?.addEventListener('change', onChange);
  return () => list?.removeEventListener('change', onChange);
};

/**
 * Whether the page is at phone width, for controls that only exist there.
 * Keep the width in step with the stylesheets. Without matchMedia, as in
 * tests, the page counts as wide.
 */
const useIsNarrow = (): boolean => useSyncExternalStore(subscribe, () => query()?.matches ?? false);

export default useIsNarrow;
