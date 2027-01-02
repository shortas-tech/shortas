import React from 'react';
import ReactDOM from 'react-dom/client';
import '@fontsource-variable/dm-sans/index.css';
import '@fontsource-variable/bricolage-grotesque/index.css';
import '@fontsource-variable/jetbrains-mono/index.css';
import 'bootstrap/dist/css/bootstrap.min.css';
import './index.css';
import App from './App';
import { captureUpgradeIntent } from './utils/upgradeIntent';

// Before Keycloak's redirects can drop `?upgrade=`.
captureUpgradeIntent();

const root = ReactDOM.createRoot(
  document.getElementById('root') as HTMLElement
);

root.render(
  <App />
);
