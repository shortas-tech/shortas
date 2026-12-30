import React, { useCallback, useEffect, useState } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import { apiService, InvitationPreviewDto } from '../services/api';
import { login } from '../config/auth';
import LoadingSpinner from './LoadingSpinner';
import PageFrame from './PageFrame';
import './DesignSystem.css';

interface InviteAcceptProps {
  authenticated: boolean;
}

const InviteAccept: React.FC<InviteAcceptProps> = ({ authenticated }) => {
  const { token } = useParams<{ token: string }>();
  const navigate = useNavigate();
  const [preview, setPreview] = useState<InvitationPreviewDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [accepting, setAccepting] = useState(false);
  const [accepted, setAccepted] = useState(false);
  const [canRetry, setCanRetry] = useState(false);
  const [loginFailed, setLoginFailed] = useState(false);

  const loadPreview = useCallback(async () => {
    if (!token) return;
    setLoading(true);
    setError(null);
    setCanRetry(false);
    try {
      const data = await apiService.invitations.previewByToken(token);
      setPreview(data);
    } catch (err: any) {
      if (err.response?.status === 404) {
        setError('This invitation link is invalid.');
      } else if (err.response?.status === 409) {
        setError('This invitation is no longer valid — it may have already been used, declined, or expired.');
      } else {
        // No response at all means the request never completed (network/server
        // down), not that the invitation itself is bad — distinguish so a
        // transient blip doesn't read the same as an expired invite.
        console.error('Failed to load invitation preview:', err);
        setError(
          err.response
            ? `Unexpected error (HTTP ${err.response.status}) while loading this invitation.`
            : "Couldn't reach the server. Check your connection and try again."
        );
        setCanRetry(true);
      }
    } finally {
      setLoading(false);
    }
  }, [token]);

  useEffect(() => { loadPreview(); }, [loadPreview]);

  const handleAccept = async () => {
    if (!token) return;
    setAccepting(true);
    try {
      await apiService.invitations.acceptByToken(token);
      setAccepted(true);
      setTimeout(() => navigate('/workspaces'), 1500);
    } catch (err: any) {
      console.error('Failed to accept invitation:', err);
      setError(err.response?.data?.message || 'Failed to accept this invitation.');
    } finally {
      setAccepting(false);
    }
  };

  const handleLogin = async () => {
    setLoginFailed(false);
    try {
      await login(window.location.href);
    } catch (err) {
      console.error('Login failed:', err);
      setLoginFailed(true);
    }
  };

  const roleLabel = (role?: string) => (role === 'Member' ? 'User' : role || 'User');

  if (loading) {
    return <PageFrame><LoadingSpinner message="Loading invitation..." /></PageFrame>;
  }
  if (error) {
    return (
      <PageFrame title={canRetry ? 'Couldn\'t load invitation' : 'Invitation unavailable'}>
        <p>{error}</p>
        {canRetry && (
          <button type="button" className="btn btn-outline" onClick={loadPreview}>
            Try again
          </button>
        )}
      </PageFrame>
    );
  }
  if (accepted) {
    return <PageFrame title="You're in!"><p role="status">Taking you to your workspaces...</p></PageFrame>;
  }
  if (!preview) return <PageFrame>{null}</PageFrame>;
  return (
    <PageFrame title={`Join "${preview.workspace_name}"`}>
      <p>
        {preview.inviter_name} invited <strong>{preview.invited_email}</strong> to join as{' '}
        <strong>{roleLabel(preview.role)}</strong>.
      </p>
      {loginFailed && (
        <div className="alert alert-error" role="alert">
          We can't sign you in right now. Please try again in a few minutes.
        </div>
      )}
      {authenticated ? (
        <button type="button" className="btn btn-primary" onClick={handleAccept} disabled={accepting}>
          {accepting ? 'Accepting...' : 'Accept invitation'}
        </button>
      ) : (
        <button type="button" className="btn btn-primary" onClick={handleLogin}>
          Log in or sign up to accept
        </button>
      )}
    </PageFrame>
  );
};

export default InviteAccept;
