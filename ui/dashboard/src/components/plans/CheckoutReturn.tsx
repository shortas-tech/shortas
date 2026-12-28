import React, { useEffect, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import { apiService } from '../../services/api';
import { planLabel } from './PlanBilling';

/** How often, and for how long, to look for the payment's confirmation. */
export const CONFIRM_POLL_MS = 3_000;
export const CONFIRM_TIMEOUT_MS = 60_000;

type State = { phase: 'confirming' } | { phase: 'confirmed'; plan: string } | { phase: 'slow' };

interface Props {
  /** Reload the plan everywhere once the subscription is confirmed. */
  onConfirmed: () => void;
}

/**
 * Shown on `/settings?checkout=…` after Polar sends the user back. Polar's
 * webhook can arrive after the user does, so ask the API to re-read the
 * subscription until it gives access, for about a minute.
 */
const CheckoutReturn: React.FC<Props> = ({ onConfirmed }) => {
  const [params, setParams] = useSearchParams();
  const checkoutId = params.get('checkout');
  const [state, setState] = useState<State | null>(null);

  useEffect(() => {
    if (!checkoutId) return;
    setState({ phase: 'confirming' });
    let done = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const started = Date.now();

    const check = async () => {
      try {
        const plan = await apiService.plans.mine({ sync: true });
        const sub = plan.billing?.subscription;
        if (!done && sub?.gives_access) {
          done = true;
          setState({ phase: 'confirmed', plan: planLabel(sub.plan_key ?? plan.plan.key) });
          onConfirmed();
          const next = new URLSearchParams(params);
          next.delete('checkout');
          setParams(next, { replace: true });
          return;
        }
      } catch {
        // Keep trying until the timeout.
      }
      if (done) return;
      if (Date.now() - started >= CONFIRM_TIMEOUT_MS) {
        done = true;
        setState({ phase: 'slow' });
        return;
      }
      timer = setTimeout(check, CONFIRM_POLL_MS);
    };
    check();
    return () => {
      done = true;
      if (timer) clearTimeout(timer);
    };
    // Only a new checkout id restarts the check.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [checkoutId]);

  if (!state) return null;
  if (state.phase === 'confirming') {
    return <div className="alert alert-info" role="status">Confirming your payment…</div>;
  }
  if (state.phase === 'confirmed') {
    return <div className="alert alert-success" role="status">Payment confirmed. You're on {state.plan}.</div>;
  }
  return (
    <div className="alert alert-warning" role="status">
      We haven't received confirmation of your payment yet. It can take a few minutes: refresh this page later. If you
      were charged and your plan still hasn't changed, contact support.
    </div>
  );
};

export default CheckoutReturn;
