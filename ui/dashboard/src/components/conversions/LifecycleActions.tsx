import React, { useState } from 'react';
import { apiService, ConversionDto } from '../../services/api';
import { Archive } from 'lucide-react';
import { useAlert } from '../../contexts/AlertContext';
import ActionsMenu from '../ActionsMenu';
import { errorMessage } from './validation';

type Action = 'activate' | 'pause' | 'archive';

const CONFIRM: Record<Action, [string, string, string]> = {
  activate: [
    'Covered routes will add shortas_cid to their destination URLs. Signed or strict destinations may reject it; exclude those routes in their options first.',
    'Activate conversion',
    'Activate',
  ],
  pause: ['New events will be rejected. Stored events are kept.', 'Pause conversion', 'Pause'],
  archive: [
    'New events will be rejected for good. Stored events are kept. This cannot be undone.',
    'Archive conversion',
    'Archive',
  ],
};

interface Props {
  conversion: ConversionDto;
  onChange: (conversion: ConversionDto) => void;
  /** False when the plan lacks conversions: activating would be refused. */
  canActivate?: boolean;
}

const LifecycleActions: React.FC<Props> = ({ conversion, onChange, canActivate = true }) => {
  const { showConfirm, showToast } = useAlert();
  const [busy, setBusy] = useState(false);
  const { status } = conversion;

  const run = async (action: Action) => {
    const [message, title, confirmLabel] = CONFIRM[action];
    const variant = action === 'archive' ? 'danger' : 'primary';
    if (!(await showConfirm(message, title, { confirmLabel, variant }))) return;
    setBusy(true);
    try {
      onChange(await apiService.conversions.changeStatus(conversion.workspace_id, conversion.id, action));
    } catch (err) {
      showToast(errorMessage(err, `Failed to ${action} the conversion`), 'error');
    } finally {
      setBusy(false);
    }
  };

  const button = (action: Action, style: string) => (
    <button type="button" className={`btn btn-sm ${style}`} disabled={busy} onClick={() => run(action)}>
      {CONFIRM[action][2]}
    </button>
  );

  if (status === 'Archived') return null;
  return (
    <>
      {canActivate && (status === 'Draft' || status === 'Paused') && button('activate', 'btn-primary')}
      {(status === 'Activating' || status === 'Active') && button('pause', 'btn-outline')}
      <ActionsMenu
        name={conversion.name}
        groups={[{
          actions: [{
            key: 'archive',
            label: 'Archive',
            icon: <Archive size={14} />,
            danger: true,
            onSelect: () => { if (!busy) run('archive'); },
          }],
        }]}
      />
    </>
  );
};

export default LifecycleActions;
