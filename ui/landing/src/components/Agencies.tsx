import React from 'react';
import './Agencies.css';
import { FolderIcon, GlobeIcon, UsersIcon } from './Icons';

const POINTS = [
  {
    icon: <FolderIcon />,
    title: 'A workspace for each client',
    text: 'Keep every client’s links and analytics apart, and switch between them from one account.',
  },
  {
    icon: <GlobeIcon />,
    title: 'Links on the client’s own domain',
    text: 'Your client points a domain at Shortas, and their links carry their brand instead of yours.',
  },
  {
    icon: <UsersIcon />,
    title: 'Clients see results, not settings',
    text: 'Invite teammates as admins who manage links, and clients as members who can only view them. Your plan covers them all.',
  },
];

const Agencies: React.FC = () => {
  return (
    <section id="agencies" className="agencies section">
      <div className="container">
        <span className="section-eyebrow">For agencies</span>
        <h2 className="section-title">Every client in their own space</h2>
        <p className="section-subtitle">
          Run links for all your clients from one account. Pro includes 10 workspaces and 10 custom domains.
        </p>

        <div className="agencies-grid">
          {POINTS.map((point) => (
            <div key={point.title} className="agencies-point">
              <div className="agencies-icon" aria-hidden="true">{point.icon}</div>
              <h3>{point.title}</h3>
              <p>{point.text}</p>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
};

export default Agencies;
