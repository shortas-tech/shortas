import React, { useState } from 'react';
import { RouteDto, WorkspaceDto } from '../../services/api';
import Dialog from '../Dialog';
import Dropdown from '../Dropdown';

interface Props {
  route: RouteDto;
  /** At least one. */
  targets: WorkspaceDto[];
  onMove: (target: WorkspaceDto) => Promise<void>;
  onClose: () => void;
}

/** Asks which workspace a route moves to. Stays open when the move is refused. */
const MoveRouteDialog: React.FC<Props> = ({ route, targets, onMove, onClose }) => {
  const [targetId, setTargetId] = useState(targets.length === 1 ? targets[0].id : '');
  const [moving, setMoving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const target = targets.find((w) => w.id === targetId);

  const move = async () => {
    if (!target) return;
    setMoving(true);
    setError(null);
    try {
      await onMove(target);
    } catch (err: any) {
      setError(err?.response?.data?.message || 'The route could not be moved. Please try again.');
      setMoving(false);
    }
  };

  return (
    <Dialog
      title="Move route"
      onClose={onClose}
      busy={moving}
      footer={
        <>
          <button type="button" className="btn btn-outline" onClick={onClose} disabled={moving}>
            Cancel
          </button>
          <button type="button" className="btn btn-primary" onClick={move} disabled={moving || !target}>
            {moving ? 'Moving...' : 'Move'}
          </button>
        </>
      }
    >
      {error && (
        <div className="alert alert-error" role="alert">
          {error}
        </div>
      )}
      <p>
        <span className="address">{route.link}</span> keeps its short link and destination. Members of the other
        workspace will see it with all its clicks, and conversions there will cover it instead of those here.
      </p>
      <div className="field">
        <span className="field-label">Move to</span>
        <Dropdown
          block
          label="Move to"
          value={targetId}
          onChange={setTargetId}
          disabled={moving}
          placeholder="Select a workspace..."
          options={targets.map((w) => ({ value: w.id, label: w.name }))}
        />
      </div>
    </Dialog>
  );
};

export default MoveRouteDialog;
