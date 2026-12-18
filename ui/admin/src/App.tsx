import React, { useEffect, useState } from 'react';
import { BrowserRouter, Route, Routes as Switch } from 'react-router-dom';
import Layout from './components/Layout';
import Overview from './pages/Overview';
import Users from './pages/Users';
import UserDetail from './pages/UserDetail';
import Routes from './pages/Routes';
import RouteDetail from './pages/RouteDetail';
import Audit from './pages/Audit';
import { isAdmin, signIn, signOut } from './config/keycloak';

type Session = 'loading' | 'admin' | 'forbidden' | { error: string };

/** The admin pages, for a signed-in system administrator. */
export const AdminRoutes: React.FC = () => (
  <Layout>
    <Switch>
      <Route path="/" element={<Overview />} />
      <Route path="/users" element={<Users />} />
      <Route path="/users/:userId" element={<UserDetail />} />
      <Route path="/routes" element={<Routes />} />
      <Route path="/routes/:routeId" element={<RouteDetail />} />
      <Route path="/audit" element={<Audit />} />
      <Route path="*" element={<p>Page not found.</p>} />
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

  if (session === 'loading') return <p className="centered muted">Signing in…</p>;
  if (session === 'forbidden') {
    return (
      <div className="centered" data-testid="not-admin">
        <h1>Not a system administrator</h1>
        <p>This panel is for users with the administrator role. Ask another administrator if you need access.</p>
        <button type="button" className="btn" onClick={signOut}>
          Sign out
        </button>
      </div>
    );
  }
  if (typeof session === 'object') {
    return (
      <div className="centered">
        <h1>Sign-in failed</h1>
        <p className="form-error">{session.error}</p>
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
