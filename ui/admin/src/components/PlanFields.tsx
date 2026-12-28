import React from 'react';
import { ENTITLEMENT_KEYS, ENTITLEMENT_KINDS, EntitlementKey, PlanPrice } from '../api';
import { PlanDraft } from '../planDraft';

interface Props {
  draft: PlanDraft;
  onChange: (draft: PlanDraft) => void;
  /** The key is fixed once the plan exists. */
  isNew?: boolean;
}

/** What each value means, for someone who does not know the keys. */
const HINTS: Record<EntitlementKey, string> = {
  conversions: 'Conversion tracking',
  mcp: 'Access from AI assistants',
  api: 'API keys for the workspaces a user owns',
  custom_domains: 'Domains a user can own',
  workspaces: 'Besides the personal workspace',
  workspace_members: 'Per workspace, besides the Owner',
  routes: 'In all the workspaces a user owns',
  monthly_clicks: 'Analytics are locked above this; links keep working',
};

/** The fields of a plan, for a new one and for an edit. */
const PlanFields: React.FC<Props> = ({ draft, onChange, isNew }) => {
  const set = (changes: Partial<PlanDraft>) => onChange({ ...draft, ...changes });

  return (
    <>
      <div className="form-grid">
        <div className="field">
          <label className="field-label" htmlFor="plan-name">Name</label>
          <input id="plan-name" value={draft.name} onChange={(e) => set({ name: e.target.value })} />
        </div>
        <div className="field">
          {isNew ? (
            <>
              <label className="field-label" htmlFor="plan-key">Key</label>
              <input
                id="plan-key"
                className="address"
                value={draft.key}
                aria-describedby="plan-key-hint"
                onChange={(e) => set({ key: e.target.value })}
              />
              <span id="plan-key-hint" className="field-hint">
                a-z, 0-9, - and _. It cannot be changed later.
              </span>
            </>
          ) : (
            <>
              <span className="field-label">Key</span>
              <span className="address field-static">{draft.key}</span>
            </>
          )}
        </div>
        <div className="field wide">
          <label className="field-label" htmlFor="plan-amount">Price</label>
          <div className="price-fields">
            <input
              id="plan-amount"
              inputMode="decimal"
              placeholder="none"
              value={draft.amount}
              aria-describedby="plan-price-hint"
              onChange={(e) => set({ amount: e.target.value })}
            />
            <input
              aria-label="Currency"
              maxLength={3}
              value={draft.currency}
              onChange={(e) => set({ currency: e.target.value })}
            />
            <select
              aria-label="Billing interval"
              value={draft.interval}
              onChange={(e) => set({ interval: e.target.value as PlanPrice['interval'] })}
            >
              <option value="month">per month</option>
              <option value="year">per year</option>
            </select>
          </div>
          <span id="plan-price-hint" className="field-hint">
            Shown in the customer dashboard. It changes neither what is charged, which is set in the payment provider,
            nor the landing page.
          </span>
        </div>
      </div>

      <fieldset className="value-fields">
        <legend>Features and limits</legend>
        {ENTITLEMENT_KEYS.map((key) => {
          const limit = draft.limits[key] ?? { count: '', unlimited: false };
          const setLimit = (changes: Partial<typeof limit>) =>
            set({ limits: { ...draft.limits, [key]: { ...limit, ...changes } } });
          return (
            <div key={key} className="ledger-row">
              <div className="stack">
                <span className="address strong">{key}</span>
                <span className="ledger-detail">{HINTS[key]}</span>
              </div>
              <div className="value-controls">
                {ENTITLEMENT_KINDS[key] === 'flag' ? (
                  <label className="check">
                    <input
                      type="checkbox"
                      aria-label={key}
                      checked={draft.flags[key] ?? false}
                      onChange={(e) => set({ flags: { ...draft.flags, [key]: e.target.checked } })}
                    />
                    {draft.flags[key] ? 'On' : 'Off'}
                  </label>
                ) : (
                  <>
                    <input
                      aria-label={key}
                      inputMode="numeric"
                      value={limit.unlimited ? '' : limit.count}
                      placeholder={limit.unlimited ? 'unlimited' : undefined}
                      disabled={limit.unlimited}
                      onChange={(e) => setLimit({ count: e.target.value })}
                    />
                    <label className="check">
                      <input
                        type="checkbox"
                        aria-label={`${key} unlimited`}
                        checked={limit.unlimited}
                        onChange={(e) => setLimit({ unlimited: e.target.checked })}
                      />
                      Unlimited
                    </label>
                  </>
                )}
              </div>
            </div>
          );
        })}
      </fieldset>
    </>
  );
};

export default PlanFields;
