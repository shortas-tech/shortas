import { useEffect, useRef } from 'react';
import { useNavigate } from 'react-router-dom';
import { useWorkspace } from '../../contexts/WorkspaceContext';
import { useAlert } from '../../contexts/AlertContext';
import { apiService } from '../../services/api';
import { takeUpgradeIntent } from '../../utils/upgradeIntent';

/**
 * Acts on an upgrade intent once the user's plan is loaded: starts checkout
 * for the plan, or shows the plan card when there is nothing to buy (already
 * subscribed). Ignored where billing is off or the plan cannot be bought.
 */
const UpgradeIntent: React.FC = () => {
  const { plan } = useWorkspace();
  const navigate = useNavigate();
  const { showToast } = useAlert();
  const handled = useRef(false);

  useEffect(() => {
    if (!plan || handled.current) return;
    handled.current = true;
    const wanted = takeUpgradeIntent();
    const billing = plan.billing;
    if (!wanted || !billing?.enabled || !billing.purchasable.includes(wanted)) return;

    if (billing.subscription?.gives_access) {
      navigate('/settings#plan');
      return;
    }
    apiService.billing
      .checkout(wanted)
      .then((url) => window.location.assign(url))
      .catch((err: any) => {
        navigate('/settings#plan');
        if (err?.response?.status !== 409) {
          showToast('Checkout could not be started. You can try again from your plan.', 'error');
        }
      });
  }, [plan, navigate, showToast]);

  return null;
};

export default UpgradeIntent;
