import React, { useEffect, useState } from 'react';
import { BrowserRouter, Link, Route, Routes as Switch } from 'react-router-dom';
import { LogOut } from 'lucide-react';
import Layout from './components/Layout';
import Logo from './components/Logo';
import PageHeader from './components/PageHeader';
import { Loading } from './components/States';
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
import { isAdmin, signIn, signOut } from './config/auth';

type Session = 'loading' | 'admin' | 'forbidden' | { error: string };

const NotFound: React.FC = () => (
  <>
    <PageHeader title="Page not found" subtitle="The admin page you requested does not exist." />
    <Link to="/" className="btn">
      Back to overview
    </Link>
  </>
);

/** What is shown instead of the panel: its logo, a rule and a message. */
const Frame: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <>
    <div className="admin-bar" />
    <main className="page-frame">
      <span className="logo">
        <Logo />
      </span>
      <div className="page-frame-body">{children}</div>
    </main>
  </>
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
      <Frame>
        <Loading text="Signing in…" />
      </Frame>
    );
  }
  if (session === 'forbidden') {
    return (
      <Frame>
        <h1 className="page-title" data-testid="not-admin">
          Not a system administrator
        </h1>
        <p>This panel is for users with the administrator role. Ask another administrator if you need access.</p>
        <button type="button" className="btn" onClick={signOut}>
          <LogOut size={14} aria-hidden="true" /> Sign out
        </button>
      </Frame>
    );
  }
  if (typeof session === 'object') {
    return (
      <Frame>
        <h1 className="page-title">Sign-in failed</h1>
        <p role="alert">{session.error}</p>
      </Frame>
    );
  }
  return (
    <BrowserRouter>
      <AdminRoutes />
    </BrowserRouter>
  );
};

export default App;
