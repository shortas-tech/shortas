import React from 'react';
import { Database, RefreshCw } from 'lucide-react';
import PageFrame from './PageFrame';
import { getKeycloakRealm } from '../config/runtimeEnv';

interface KeycloakErrorProps {
  error: string;
  onRetry: () => void;
  onEnableMockData: () => void;
}

const KeycloakError: React.FC<KeycloakErrorProps> = ({ error, onRetry, onEnableMockData }) => {
  const getErrorType = (errorMessage: string) => {
    if (errorMessage.includes('not reachable') || errorMessage.includes('Failed to fetch')) {
      return 'server';
    } else if (errorMessage.includes('realm') && errorMessage.includes('not found')) {
      return 'realm';
    } else if (errorMessage.includes('client') && errorMessage.includes('not properly configured')) {
      return 'client';
    }
    return 'general';
  };

  const errorType = getErrorType(error);

  const getTitle = () => {
    switch (errorType) {
      case 'server': return 'Keycloak Server Not Running';
      case 'realm': return 'Keycloak Realm Not Found';
      case 'client': return 'Keycloak Client Not Configured';
      default: return 'Authentication Error';
    }
  };

  const getSolutions = () => {
    switch (errorType) {
      case 'server':
        return [
          'Start Keycloak server on port 8080',
          'Run: ./test-keycloak.sh to verify connectivity',
          'Or use mock data mode for development'
        ];
      case 'realm':
        return [
          `Create the "${getKeycloakRealm()}" realm in the Keycloak admin console, or set REACT_APP_KEYCLOAK_REALM`,
          'Access admin console at http://localhost:8080/admin',
          'Or use mock data mode for development'
        ];
      case 'client':
        return [
          'Create "shortas-dashboard" client in Keycloak',
          'Set client as public OpenID Connect client',
          'Configure redirect URIs: http://localhost:3000/*',
          'Or use mock data mode for development'
        ];
      default:
        return [
          'Check Keycloak server status',
          'Verify realm and client configuration',
          'Or use mock data mode for development'
        ];
    }
  };

  return (
    <PageFrame title={getTitle()}>
      <div className="alert alert-error" role="alert">{error}</div>

      <h2 className="ledger-title">Solutions:</h2>
      <ul>
        {getSolutions().map((solution, index) => (
          <li key={index}>{solution}</li>
        ))}
      </ul>

      <div className="frame-actions">
        <button type="button" className="btn btn-primary" onClick={onRetry}>
          <RefreshCw size={16} aria-hidden="true" />
          Retry Connection
        </button>
        <button type="button" className="btn btn-outline" onClick={onEnableMockData}>
          <Database size={16} aria-hidden="true" />
          Use Mock Data Instead
        </button>
      </div>

      <h2 className="ledger-title">Quick Test:</h2>
      <code>./test-keycloak.sh</code>
      <p className="field-hint">Run this script to test your Keycloak setup</p>
      <h2 className="ledger-title">Mock Data Mode:</h2>
      <code>REACT_APP_USE_MOCK_DATA=true</code>
      <p className="field-hint">Add this to .env.local to bypass Keycloak</p>
    </PageFrame>
  );
};

export default KeycloakError;
