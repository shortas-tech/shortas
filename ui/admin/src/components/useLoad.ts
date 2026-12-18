import { useCallback, useEffect, useState } from 'react';
import { errorMessage } from '../api';

export interface Loaded<T> {
  data: T | null;
  error: string | null;
  loading: boolean;
  reload: () => void;
}

/** Loads `load()` now and whenever `deps` change; `reload` loads again. */
export function useLoad<T>(load: () => Promise<T>, deps: unknown[]): Loaded<T> {
  const [state, setState] = useState<{ data: T | null; error: string | null; loading: boolean }>({
    data: null,
    error: null,
    loading: true,
  });
  const [round, setRound] = useState(0);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const run = useCallback(load, deps);

  useEffect(() => {
    let current = true;
    setState((s) => ({ ...s, loading: true }));
    run()
      .then((data) => current && setState({ data, error: null, loading: false }))
      .catch((e) => current && setState({ data: null, error: errorMessage(e), loading: false }));
    return () => {
      current = false;
    };
  }, [run, round]);

  return { ...state, reload: () => setRound((r) => r + 1) };
}
