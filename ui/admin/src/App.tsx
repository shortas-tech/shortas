import React, { useEffect, useState } from 'react';
import { BrowserRouter, Link, Route, Routes as Switch } from 'react-router-dom';
import { AlertCircle, Compass, LogOut, ShieldAlert } from 'lucide-react';
import Layout, { BrandMark } from './components/Layout';
import Overview from './pages/Overview';
import Review from './pages/Review';
import Users from './pages/Users';
import UserDetail from './pages/UserDetail';
import Plans from './pages/Plans';
import NewPlan from './pages/NewPlan';
import PlanDetail from './pages/PlanDetail';
import Workspaces from './pages/Workspaces';
import WorkspaceDetail from './pages/WorkspaceDetail';
import Domains from './pages/Domains';
import DomainDetail from './pages/DomainDetail';
import Routes from './pages/Routes';
import RouteDetail from './pages/RouteDetail';
import Audit from './pages/Audit';
import { isAdmin, signIn, signOut } from './config/keycloak';

type Session = 'loading' | 'admin' | 'forbidden' | { error: string };

const NotFound: React.FC = () => (
  <div className="panel">
    <div className="empty-state">
      <div className="empty-state-icon" aria-hidden="true">
        <Compass size={20} />
      </div>
      <h2>Page not found.</h2>
      <p className="muted small">The admin page you requested does not exist.</p>
      <Link to="/" className="btn btn-sm">
        Back to overview
      </Link>
    </div>
  </div>
);

/** The admin pages, for a signed-in system administrator. */
export const AdminRoutes: React.FC = () => (
  <Layout>
    <Switch>
      <Route path="/" element={<Overview />} />
      <Route path="/review" element={<Review />} />
      <Route path="/users" element={<Users />} />
      <Route path="/users/:userId" element={<UserDetail />} />
      <Route path="/workspaces" element={<Workspaces />} />
      <Route path="/workspaces/:workspaceId" element={<WorkspaceDetail />} />
      <Route path="/domains" element={<Domains />} />
      <Route path="/domains/:domainId" element={<DomainDetail />} />
      <Route path="/plans" element={<Plans />} />
      <Route path="/plans/new" element={<NewPlan />} />
      <Route path="/plans/:planId" element={<PlanDetail />} />
      <Route path="/routes" element={<Routes />} />
      <Route path="/routes/:routeId" element={<RouteDetail />} />
      <Route path="/audit" element={<Audit />} />
      <Route path="*" element={<NotFound />} />
    </Switch>
  </Layout>
);

const App: React.FC = () => {
  const [session, setSession] = useState<Session>('loading');

  useEffect(() => {
    signIn()
      .then(() => setSession(isAdmin() ? 'admin' : 'forbidden'))
      .catch((e) => setSession({ error: e instanceof Error ? e.message : 'Sign-in failed' }));
  }, []);

  if (session === 'loading') {
    return (
      <div className="state-screen">
        <div className="state-card">
          <BrandMark />
          <div className="loading-state" style={{ padding: '0.25rem 0' }}>
            <span className="spinner" aria-hidden="true" />
            <span>Signing in…</span>
          </div>
        </div>
      </div>
    );
  }
  if (session === 'forbidden') {
    return (
      <div className="state-screen">
        <div className="state-card" data-testid="not-admin">
          <div className="state-card-icon state-card-icon-danger" aria-hidden="true">
            <ShieldAlert size={22} />
          </div>
          <h1>Not a system administrator</h1>
          <p>This panel is for users with the administrator role. Ask another administrator if you need access.</p>
          <button type="button" className="btn" onClick={signOut}>
            <LogOut size={15} aria-hidden="true" /> Sign out
          </button>
        </div>
      </div>
    );
  }
  if (typeof session === 'object') {
    return (
      <div className="state-screen">
        <div className="state-card">
          <div className="state-card-icon state-card-icon-danger" aria-hidden="true">
            <AlertCircle size={22} />
          </div>
          <h1>Sign-in failed</h1>
          <p className="form-error">{session.error}</p>
        </div>
      </div>
    );
  }
  return (
    <BrowserRouter>
      <AdminRoutes />
    </BrowserRouter>
  );
};

export default App;
