import React, { useEffect, useRef } from 'react';
import './ConsentBanner.css';
import { CloseIcon } from './Icons';
import { choose, closeSettings, useConsent } from '../consent/consent';

/**
 * Asks whether visits may be measured. It doesn't block the page. Both answers
 * look the same and take one click. The footer opens it again.
 */
const ConsentBanner: React.FC = () => {
  const { enabled, accepted, settingsOpen } = useConsent();
  const banner = useRef<HTMLElement>(null);

  // Opened from the footer, far from here in the page: go to it and back.
  useEffect(() => {
    if (!settingsOpen) return;
    const opener = document.activeElement;
    banner.current?.focus();
    return () => { if (opener instanceof HTMLElement) opener.focus({ preventScroll: true }); };
  }, [settingsOpen]);

  if (!enabled || (accepted !== null && !settingsOpen)) return null;

  return (
    <aside className="consent" aria-labelledby="consent-title" ref={banner} tabIndex={-1}>
      <div className="container consent-inner">
        <div>
          <h2 id="consent-title" className="consent-title">May we count your visit?</h2>
          <p className="consent-text">
            We use Google Analytics to see how visitors find this page and what they click. Google receives this data and
            sets cookies. Nothing is measured unless you accept. <a href="/cookies/" className="text-link">Cookie policy</a>
          </p>
          {accepted !== null && (
            <p className="consent-text"><strong>Your choice now: {accepted ? 'accepted' : 'rejected'}.</strong></p>
          )}
        </div>
        <div className="consent-actions">
          <button type="button" className="btn btn-secondary" onClick={() => choose(false)}>Reject</button>
          <button type="button" className="btn btn-secondary" onClick={() => choose(true)}>Accept</button>
        </div>
        {accepted !== null && (
          <button type="button" className="consent-close" aria-label="Close cookie settings" onClick={closeSettings}>
            <CloseIcon width={18} height={18} />
          </button>
        )}
      </div>
    </aside>
  );
};

export default ConsentBanner;
