import React, { useState } from 'react';
import { apiService, ConversionDto } from '../../services/api';
import { useAlert } from '../../contexts/AlertContext';
import Dropdown from '../Dropdown';
import LedgerSection from '../LedgerSection';
import SecretDialog from './SecretDialog';
import Snippet from './Snippet';
import { refundSnippet, scriptSnippet, serverSnippet, SECRET_PLACEHOLDER, stepSnippet } from './snippets';
import { errorMessage } from './validation';

interface Props {
  conversion: ConversionDto;
  /** Undefined while the conversion has none. */
  domain?: string;
  canManage: boolean;
  onChange: (conversion: ConversionDto) => void;
  onTestSent: () => void;
}

function testFailure(err: any): string {
  switch (err?.response?.status) {
    case 400:
      return 'The short domain does not know this conversion or step yet. Try again in a minute.';
    case 429:
    case 503:
      return 'The short domain is busy. Try again shortly.';
    default:
      return 'The short domain could not be reached. Check that it is set up.';
  }
}

const InstallView: React.FC<Props> = ({ conversion, domain, canManage, onChange, onTestSent }) => {
  const { showConfirm, showToast } = useAlert();
  const [step, setStep] = useState(conversion.steps[0]?.key ?? '');
  const [sending, setSending] = useState(false);
  const [rotating, setRotating] = useState(false);
  const [secret, setSecret] = useState<string | null>(null);

  const sendTest = async () => {
    if (!domain) return;
    setSending(true);
    try {
      await apiService.conversions.sendTestEvent(domain, conversion.public_key, step);
      showToast('Test event sent', 'success');
      onTestSent();
    } catch (err) {
      showToast(testFailure(err), 'error');
    } finally {
      setSending(false);
    }
  };

  const rotate = async () => {
    const confirmed = await showConfirm(
      'The current secret key will stop working within minutes. Servers need the new one.',
      'Rotate secret key',
      { confirmLabel: 'Rotate', variant: 'danger' }
    );
    if (!confirmed) return;
    setRotating(true);
    try {
      const { secret_key: secretKey, ...rotated } = await apiService.conversions.rotateSecret(conversion.workspace_id, conversion.id);
      setSecret(secretKey);
      onChange(rotated);
    } catch (err) {
      showToast(errorMessage(err, 'Failed to rotate the secret key'), 'error');
    } finally {
      setRotating(false);
    }
  };

  const archived = conversion.status === 'Archived';
  return (
    <div className="cv-form">
      {!domain && (
        <div className="alert alert-warning">{conversion.domain_id
            ? 'The short domain’s name could not be loaded. Replace YOUR-SHORT-DOMAIN.'
            : 'Choose a short domain to complete these snippets.'}</div>
      )}
      <LedgerSection title="1. Script" summary="Put it on the landing page and on every page that reports a step.">
        <Snippet label="script" code={scriptSnippet(conversion, domain)} />
        <p className="field-hint">
          Add data-consent="required" to the second element to send nothing until shortas.consent(true).
        </p>
      </LedgerSection>
      <LedgerSection title="2. Steps" summary="Call each when its step happens.">
        <Snippet label="step calls" code={stepSnippet(conversion)} />
      </LedgerSection>
      <LedgerSection
        title="3. Server"
        summary={<>Replace CLICK_ID with shortas.clickId("{conversion.public_key}"), passed to your server with the form or order, and {SECRET_PLACEHOLDER} with the secret key.</>}
      >
        <Snippet label="server request" code={serverSnippet(conversion, domain)} />
        <Snippet label="refund request" code={refundSnippet(conversion, domain)} />
        {canManage && !archived && (
          <button type="button" className="btn btn-outline" disabled={rotating} onClick={rotate}>Rotate secret key</button>
        )}
      </LedgerSection>
      <LedgerSection
        title="Test"
        summary="Sends a browser event from this page. It appears in the event log marked as a test and is not counted."
      >
        <div className="cv-test">
          <Dropdown
            label="Step"
            value={step}
            onChange={setStep}
            options={conversion.steps.map((s) => ({ value: s.key, label: s.name }))}
          />
          <button type="button" className="btn btn-outline" disabled={!domain || archived || sending} onClick={sendTest}>
            {sending ? 'Sending...' : 'Send test event'}
          </button>
        </div>
      </LedgerSection>
      {secret && <SecretDialog secret={secret} onClose={() => setSecret(null)} />}
    </div>
  );
};

export default InstallView;
