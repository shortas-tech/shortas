import React, { useEffect } from 'react';
import { useLocation, useNavigate } from 'react-router-dom';
import { apiService } from '../../services/api';

interface Props {
  /** Reload the plan everywhere once the subscription was read again. */
  onSynced: () => void;
}

/**
 * Handles `/settings?billing=return`, where Polar's customer portal sends the
 * user back to. The plan may have changed there, so the API re-reads the
 * subscription once. Nothing polls: the user may have only read an invoice.
 */
const PortalReturn: React.FC<Props> = ({ onSynced }) => {
  const { search, hash } = useLocation();
  const navigate = useNavigate();
  const params = new URLSearchParams(search);
  const returned = params.get('billing') === 'return';

  useEffect(() => {
    if (!returned) return;
    params.delete('billing');
    // Keeps #plan, which the settings page scrolls to.
    navigate({ search: params.toString(), hash }, { replace: true });
    apiService.plans
      .mine({ sync: true })
      .then(onSynced)
      // The webhook updates the plan too, so the card is right on the next visit.
      .catch(() => undefined);
    // Only a new return starts another sync.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [returned]);

  return null;
};

export default PortalReturn;
