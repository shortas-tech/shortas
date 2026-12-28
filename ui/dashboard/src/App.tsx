import React, { useCallback, useState, useEffect } from 'react';
import { BrowserRouter as Router, Routes, Route, Navigate } from 'react-router-dom';
// Global styles load before any component, so a component's own rules win
// over these at equal specificity.
import './App.css';
import './components/DesignSystem.css';
import { initAuth, login, updateToken } from './config/auth';
import { useMockData } from './config/development';
import { apiService, ACCOUNT_SUSPENDED_EVENT, isAccountSuspended, TERMS_NOT_ACCEPTED_EVENT, TermsStatus } from './services/api';
import { ThemeProvider } from './contexts/ThemeContext';
import { AlertProvider, useAlert } from './contexts/AlertContext';
import { WorkspaceProvider } from './contexts/WorkspaceContext';
import { peekUpgradeIntent } from './utils/upgradeIntent';
import UpgradeIntent from './components/plans/UpgradeIntent';
import Dashboard from './components/DashboardUnified';
import RoutesPage from './components/routes/RoutesPage';
import Domains from './components/Domains';
import Workspaces from './components/Workspaces';
import Settings from './components/SettingsUnified';
import Clickstream from './components/ClickstreamUnified';
import Conversions from './components/conversions/Conversions';
import AiAssistants from './components/AiAssistants';
import ApiKeys from './components/ApiKeys';
import Layout from './components/LayoutUnified';
import LoadingSpinner from './components/LoadingSpinner';
import LoggedOut from './components/LoggedOut';
import KeycloakError from './components/KeycloakError';
import AccountSuspended from './components/AccountSuspended';
import TermsAcceptance from './components/TermsAcceptance';
import InitializationWizard from './components/InitializationWizard';
import InviteAccept from './components/InviteAccept';

interface AppState {
  keycloakInitialized: boolean;
  authenticated: boolean;
  loading: boolean;
  error: string | null;
  needsInitialization: boolean;
  checkingInitialization: boolean;
}

function AppContent() {
  const { showToast } = useAlert();
  const [state, setState] = useState<AppState>({
    keycloakInitialized: false,
    authenticated: false,
    loading: true,
    error: null,
    needsInitialization: false,
    checkingInitialization: true,
  });
  // A system administrator blocked the account: nothing but the suspended
  // screen is shown, and no workspace data is loaded.
  const [suspended, setSuspended] = useState(false);

  useEffect(() => {
    const onSuspended = () => setSuspended(true);
    window.addEventListener(ACCOUNT_SUSPENDED_EVENT, onSuspended);
    return () => window.removeEventListener(ACCOUNT_SUSPENDED_EVENT, onSuspended);
  }, []);

  // Terms the user still has to accept: only that screen is shown. Accepting
  // starts the app again, at the address the user was going to.
  const [terms, setTerms] = useState<TermsStatus | null>(null);
  const [starts, setStarts] = useState(0);

  const readTerms = useCallback(async () => {
    const me = await apiService.user.me().catch(() => null);
    if (me?.terms?.required) setTerms(me.terms);
  }, []);

  useEffect(() => {
    window.addEventListener(TERMS_NOT_ACCEPTED_EVENT, readTerms);
    return () => window.removeEventListener(TERMS_NOT_ACCEPTED_EVENT, readTerms);
  }, [readTerms]);

  const startAgain = () => {
    setState((prev) => ({ ...prev, loading: true, checkingInitialization: true }));
    setTerms(null);
    setStarts((n) => n + 1);
  };

  useEffect(() => {
    let refresh: ReturnType<typeof setInterval> | undefined;
    const initKeycloak = async () => {
      try {
        // Skip Keycloak initialization in mock data mode
        if (useMockData) {
          console.log('Mock data mode enabled - skipping Keycloak initialization');
          setState({
            keycloakInitialized: true,
            authenticated: true, // Mock authenticated state
            loading: false,
            error: null,
            needsInitialization: false,
            checkingInitialization: false,
          });
          return;
        }

        // Initialize Keycloak using the protected initialization function
        const authenticated = await initAuth();

        if (!authenticated) {
          // A visitor who came to buy a plan goes straight to sign-in (where
          // they can also sign up) instead of the signed-out page.
          if (peekUpgradeIntent()) {
            await login();
            return;
          }
          setState({
            keycloakInitialized: true,
            authenticated: false,
            loading: false,
            error: null,
            needsInitialization: false,
            checkingInitialization: false,
          });
          return;
        }

        // Set up token refresh
        refresh = setInterval(() => {
          updateToken(70).catch(() => {
            console.error('Failed to refresh token');
          });
        }, 60000); // Refresh every minute

        // A suspended account may only read its own profile: check it first,
        // so nothing else is requested.
        const me = await apiService.user.me().catch(() => null);
        if (me?.is_blocked) {
          setSuspended(true);
          setState({
            keycloakInitialized: true,
            authenticated: true,
            loading: false,
            error: null,
            needsInitialization: false,
            checkingInitialization: false,
          });
          return;
        }

        if (me?.terms?.required) {
          setTerms(me.terms);
          setState({
            keycloakInitialized: true,
            authenticated: true,
            loading: false,
            error: null,
            needsInitialization: false,
            checkingInitialization: false,
          });
          return;
        }

        // Check if user needs to go through setup wizard
        try {
          console.log('Checking if user needs initialization...');

          // Check initialization status using the dedicated endpoint
          const initStatus = await apiService.user.getInitializationStatus();

          if (initStatus.needs_initialization) {
            console.log('User needs initialization - redirecting to setup wizard');
            console.log(`Has workspaces: ${initStatus.has_workspaces}, Has domains: ${initStatus.has_domains}, Has user settings: ${initStatus.has_user_settings}`);
          } else {
            console.log('User already initialized');
          }

          setState({
            keycloakInitialized: true,
            authenticated: true,
            loading: false,
            error: null,
            needsInitialization: initStatus.needs_initialization,
            checkingInitialization: false,
          });
        } catch (error) {
          console.error('Failed to check initialization status:', error);
          if (isAccountSuspended(error)) {
            setSuspended(true);
          }
          // On error, assume user needs initialization to be safe
          setState({
            keycloakInitialized: true,
            authenticated: true,
            loading: false,
            error: null,
            needsInitialization: true,
            checkingInitialization: false,
          });
        }
      } catch (error) {
        console.error('Keycloak initialization failed:', error);
        setState({
          keycloakInitialized: false,
          authenticated: false,
          loading: false,
          error: 'Failed to initialize authentication. Please try again.',
          needsInitialization: false,
          checkingInitialization: false,
        });
      }
    };

    initKeycloak();
    return () => clearInterval(refresh);
  }, [starts]);

  if (state.loading || state.checkingInitialization) {
    return <LoadingSpinner message={state.loading ? "Initializing authentication..." : "Checking setup status..."} />;
  }

  if (state.authenticated && suspended) {
    return <AccountSuspended />;
  }

  if (state.authenticated && terms) {
    return <TermsAcceptance terms={terms} onAccepted={startAgain} onOutdated={readTerms} />;
  }

  if (state.error) {
    return (
      <KeycloakError 
        error={state.error}
        onRetry={() => window.location.reload()}
        onEnableMockData={() => {
          showToast('Please add REACT_APP_USE_MOCK_DATA=true to your .env.local file and restart the app.', 'info');
        }}
      />
    );
  }

  return (
      <Router>
        <Routes>
        {/* Public Routes */}
        <Route path="/logged-out" element={<LoggedOut onLogin={() => login()} />} />
        <Route path="/invite/:token" element={<InviteAccept authenticated={state.authenticated} />} />

        {/* Setup Wizard - Protected but outside Layout */}
        <Route path="/setup" element={
          state.authenticated ? (
            <InitializationWizard onComplete={() => {
              // Refresh the page or update state to reflect completion
              setState(prev => ({ ...prev, needsInitialization: false }));
            }} />
          ) : (
            <Navigate to="/logged-out" replace />
          )
        } />

        {/* Protected Routes */}
        <Route path="/*" element={
          !state.authenticated ? (
            <Navigate to="/logged-out" replace />
          ) : state.needsInitialization ? (
            <Navigate to="/setup" replace />
          ) : (
            <WorkspaceProvider>
              <UpgradeIntent />
              <Layout>
                <Routes>
                  <Route path="/" element={<Navigate to="/dashboard" replace />} />
                  <Route path="/dashboard" element={<Dashboard />} />
                  <Route path="/routes/*" element={<RoutesPage />} />
                  <Route path="/domains" element={<Domains />} />
                  <Route path="/workspaces" element={<Workspaces />} />
                  <Route path="/clickstream" element={<Clickstream />} />
                  <Route path="/conversions/*" element={<Conversions />} />
                  <Route path="/ai" element={<AiAssistants />} />
                  <Route path="/api-keys" element={<ApiKeys />} />
                  <Route path="/settings" element={<Settings />} />
                  <Route path="*" element={<Navigate to="/dashboard" replace />} />
                </Routes>
              </Layout>
            </WorkspaceProvider>
          )
        } />
      </Routes>
    </Router>
  );
}

const App: React.FC = () => (
  <ThemeProvider>
    <AlertProvider>
      <AppContent />
    </AlertProvider>
  </ThemeProvider>
);

export default App;
