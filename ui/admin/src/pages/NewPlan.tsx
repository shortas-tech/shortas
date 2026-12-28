import React, { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { api, errorMessage } from '../api';
import LedgerSection from '../components/LedgerSection';
import Notice from '../components/Notice';
import PageHeader from '../components/PageHeader';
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
      const plan = await api.createPlan({ ...fromDraft(draft), is_default: false });
      navigate(`/plans/${plan.id}`, { replace: true });
    } catch (err) {
      setError(errorMessage(err));
      setBusy(false);
    }
  };

  return (
    <div className="page-narrow">
      <PageHeader
        title="New plan"
        subtitle="Nobody is on it until you move them to it or make it the default."
        back={{ to: '/plans', label: 'Plans' }}
      />
      <form onSubmit={create} aria-label="New plan" noValidate>
        <LedgerSection id="details-title" title="Details">
          <div className="ledger-body">
            <PlanFields draft={draft} onChange={setDraft} isNew />
            {error && (
              <Notice tone="bad" role="alert">
                {error}
              </Notice>
            )}
            <div className="form-buttons">
              <button type="submit" className="btn btn-primary" disabled={busy}>
                {busy ? 'Saving…' : 'Create plan'}
              </button>
            </div>
          </div>
        </LedgerSection>
      </form>
    </div>
  );
};

export default NewPlan;
