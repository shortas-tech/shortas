import React, { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { Check, ChevronLeft, ChevronRight } from 'lucide-react';
import { apiService, CreateDomainDto } from '../services/api';
import LoadingSpinner from './LoadingSpinner';
import PageFrame from './PageFrame';
import './DesignSystem.css';

const STEPS = ['Domain', 'Complete'];

interface InitializationWizardProps {
  onComplete?: () => void;
}

const InitializationWizard: React.FC<InitializationWizardProps> = ({ onComplete }) => {
  const navigate = useNavigate();
  const [currentStep, setCurrentStep] = useState(1);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [completed, setCompleted] = useState(false);

  // Form data
  const [domainName, setDomainName] = useState('');
  // A custom domain is optional — without one, links are created on the
  // shared domain(s) and a domain can be added later from the Domains page.
  const [skipDomain, setSkipDomain] = useState(false);
  const [sharedDomains, setSharedDomains] = useState<string[]>([]);

  useEffect(() => {
    apiService.domains
      .listShared()
      .then((domains) => setSharedDomains(domains.map((d) => d.name)))
      .catch(() => setSharedDomains([]));
  }, []);

  const sharedDomainLabel = sharedDomains.length > 0 ? sharedDomains.join(', ') : 'the shared domain';

  const canProceed = () => {
    switch (currentStep) {
      case 1:
        return skipDomain || domainName.trim().length > 0;
      default:
        return true;
    }
  };

  const handleNext = () => {
    if (canProceed() && currentStep < STEPS.length) {
      setCurrentStep(currentStep + 1);
      setError(null);
    }
  };

  const handleBack = () => {
    if (currentStep > 1) {
      setCurrentStep(currentStep - 1);
      setError(null);
    }
  };

  const handleFinish = async () => {
    setLoading(true);
    setError(null);

    try {
      // Step 1: Initialize user (create default workspace and user settings)
      console.log('Initializing user account...');
      const initResponse = await apiService.user.initialize();
      console.log('User initialization completed:', initResponse.message);

      // Step 2: Create the domain (optional)
      if (!skipDomain) {
        console.log('Creating domain:', domainName);
        const domainData: CreateDomainDto = {
          name: domainName.trim().toLowerCase(),
        };

        await apiService.domains.create(domainData);
        console.log('Domain created successfully');
      }

      setCompleted(true);
      setLoading(false);

      // Notify parent that setup is complete
      if (onComplete) {
        onComplete();
      }

      // Redirect to dashboard after 2 seconds
      setTimeout(() => {
        navigate('/');
      }, 2000);
    } catch (err: any) {
      console.error('Initialization failed:', err);
      setError(err.response?.data?.message || err.message || 'Failed to complete initialization. Please try again.');
      setLoading(false);
    }
  };

  if (completed) {
    return (
      <PageFrame title="Setup Complete!">
        <p role="status">Your account has been initialized successfully. Redirecting to dashboard...</p>
      </PageFrame>
    );
  }

  const domainStep = (
    <>
      <h2 className="ledger-title">Configure Your Domain</h2>
      <p>Enter your own domain to use for short links, or skip this step and start with {sharedDomainLabel}.</p>
      <div className="field">
        <label className="field-label" htmlFor="domain-name">Domain Name{skipDomain ? '' : ' *'}</label>
        <input
          id="domain-name"
          type="text"
          inputMode="url"
          autoCapitalize="none"
          className="form-control"
          aria-describedby="domain-name-note"
          value={domainName}
          onChange={(e) => setDomainName(e.target.value)}
          placeholder="example.com"
          disabled={skipDomain}
          autoFocus
        />
        <p id="domain-name-note" className="field-hint">Enter your domain without http:// or https://</p>
      </div>
      <label className="choice-row" htmlFor="skip-domain">
        <input
          id="skip-domain"
          type="checkbox"
          className="check"
          checked={skipDomain}
          onChange={(e) => setSkipDomain(e.target.checked)}
        />
        <span>
          I don't have a spare domain — use {sharedDomainLabel} for now
          <small className="ledger-detail"> You can add your own domain any time later from the Domains page.</small>
        </span>
      </label>
    </>
  );

  const reviewStep = (
    <>
      <h2 className="ledger-title">Review & Complete</h2>
      <p>Review your settings and complete the setup.</p>
      <dl className="facts">
        <div>
          <dt>Domain</dt>
          <dd>{skipDomain ? `No custom domain — links will use ${sharedDomainLabel}` : domainName.trim()}</dd>
          {skipDomain && <dd className="ledger-detail">You can add your own domain later from the Domains page.</dd>}
        </div>
      </dl>
    </>
  );

  return (
    <PageFrame title="Welcome to Shortas" subtitle="Let's get your account set up in just a few steps">
      <ol className="frame-steps" aria-label="Steps">
        {STEPS.map((label, index) => (
          <li key={label} aria-current={currentStep === index + 1 ? 'step' : undefined}>
            {index + 1}. {label}
          </li>
        ))}
      </ol>

      {loading ? (
        <LoadingSpinner message="Setting up your account..." />
      ) : (
        <>
          {currentStep === 1 ? domainStep : reviewStep}
          {error && <div className="alert alert-error" role="alert">{error}</div>}
          <div className="frame-actions frame-nav">
            <button type="button" className="btn btn-outline" onClick={handleBack} disabled={currentStep === 1}>
              <ChevronLeft size={16} aria-hidden="true" />
              Back
            </button>
            {currentStep < STEPS.length ? (
              <button type="button" className="btn btn-primary" onClick={handleNext} disabled={!canProceed()}>
                Next
                <ChevronRight size={16} aria-hidden="true" />
              </button>
            ) : (
              <button type="button" className="btn btn-primary" onClick={handleFinish}>
                <Check size={16} aria-hidden="true" />
                Complete Setup
              </button>
            )}
          </div>
        </>
      )}
    </PageFrame>
  );
};

export default InitializationWizard;
