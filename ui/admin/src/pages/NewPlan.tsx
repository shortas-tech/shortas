import React, { useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { AlertCircle, ArrowLeft } from 'lucide-react';
import { api, errorMessage } from '../api';
import PlanFields from '../components/PlanFields';
import { fromDraft, toDraft } from '../planDraft';

/** Creates a plan. Nobody is on it until they are moved to it. */
const NewPlan: React.FC = () => {
  const navigate = useNavigate();
  const [draft, setDraft] = useState(() => toDraft());
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const create = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const plan = await api.createPlan({ ...fromDraft(draft), isDefault: false });
      navigate(`/plans/${plan.id}`, { replace: true });
    } catch (err) {
      setError(errorMessage(err));
      setBusy(false);
    }
  };

  return (
    <>
      <div>
        <Link to="/plans" className="back-link">
          <ArrowLeft size={14} aria-hidden="true" /> Plans
        </Link>
        <div className="page-header">
          <div className="page-header-main">
            <h1>New plan</h1>
            <p className="page-subtitle">Nobody is on it until you move them to it or make it the default.</p>
          </div>
        </div>
      </div>
      <form className="panel" onSubmit={create} aria-label="New plan" noValidate>
        <div className="panel-body">
          <PlanFields draft={draft} onChange={setDraft} isNew />
          {error && (
            <div className="alert alert-error" role="alert">
              <AlertCircle size={16} aria-hidden="true" />
              <span>{error}</span>
            </div>
          )}
          <div className="actions">
            <button type="submit" className="btn btn-primary" disabled={busy}>
              {busy ? 'Saving…' : 'Create plan'}
            </button>
          </div>
        </div>
      </form>
    </>
  );
};

export default NewPlan;
