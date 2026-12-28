import React, { useState } from 'react';
import { LogOut } from 'lucide-react';
import { logout } from '../config/auth';
import { getPolicyLinks } from '../config/runtimeEnv';
import { apiService, TermsStatus } from '../services/api';
import PageFrame from './PageFrame';

interface TermsAcceptanceProps {
  terms: TermsStatus;
  /** The user accepted: go on to where they were going. */
  onAccepted: () => void;
  /** Another version became current meanwhile: read it again. */
  onOutdated: () => Promise<void>;
}

const Policy: React.FC<{ href?: string; children: string }> = ({ href, children }) =>
  href ? <a href={href} target="_blank" rel="noopener noreferrer">{children}</a> : <>{children}</>;

/**
 * Shown instead of the dashboard until the user accepts the current Terms:
 * the API refuses everything else.
 */
const TermsAcceptance: React.FC<TermsAcceptanceProps> = ({ terms, onAccepted, onOutdated }) => {
  const [agreed, setAgreed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const links = getPolicyLinks();

  const submit = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!agreed) {
      setError('Tick the box to agree to the Terms, or sign out.');
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await apiService.user.acceptTerms(terms.version);
      onAccepted();
    } catch (e: any) {
      if (e?.response?.status === 409) {
        setAgreed(false);
        await onOutdated();
        setError('The Terms changed while this page was open. Please read the current version.');
      } else {
        setError("Your answer couldn't be saved. Try again.");
      }
      setBusy(false);
    }
  };

  return (
    <PageFrame
      title={terms.previously_accepted ? 'Our Terms have changed' : 'Before you start'}
      subtitle={`Terms of ${terms.version}`}
      testId="terms-acceptance"
    >
      <p>
        {terms.previously_accepted
          ? 'Please read the new version. Your links keep working in the meantime.'
          : 'To use Shortas, please read and accept the Terms.'}
      </p>
      <form onSubmit={submit} noValidate>
        <div className="terms-choice">
          <input
            id="accept-terms"
            type="checkbox"
            className="check"
            checked={agreed}
            aria-invalid={error ? true : undefined}
            aria-describedby={error ? 'accept-terms-error' : undefined}
            onChange={(e) => { setAgreed(e.target.checked); setError(null); }}
          />
          <label htmlFor="accept-terms">
            I agree to the <Policy href={links.terms}>Terms</Policy>, including
            the <Policy href={links.dpa}>data processing agreement</Policy>.
          </label>
        </div>
        {error && <p id="accept-terms-error" className="field-error" role="alert">{error}</p>}
        <p className="field-hint">
          The <Policy href={links.privacy}>privacy policy</Policy> explains how we handle your data.
        </p>
        <div className="frame-actions">
          <button type="submit" className="btn btn-primary" disabled={busy}>Accept and continue</button>
          <button type="button" className="btn btn-outline" onClick={() => logout()}>
            <LogOut size={16} aria-hidden="true" />
            Sign out
          </button>
        </div>
      </form>
    </PageFrame>
  );
};

export default TermsAcceptance;
