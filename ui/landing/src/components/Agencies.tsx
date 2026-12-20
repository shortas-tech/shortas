import React, { useState } from 'react';
import './Agencies.css';
import { FolderIcon, GlobeIcon, UsersIcon } from './Icons';

const POINTS = [
  {
    icon: <FolderIcon width={20} height={20} />,
    title: 'A workspace for each client',
    text: 'Keep every client’s links and analytics apart, and switch between them from one account.',
  },
  {
    icon: <GlobeIcon width={20} height={20} />,
    title: 'Links on the client’s own domain',
    text: 'Your client points a domain at Shortas, and their links carry their brand instead of yours.',
  },
  {
    icon: <UsersIcon width={20} height={20} />,
    title: 'Clients see results, not settings',
    text: 'Invite teammates as admins who manage links, and clients as members who can only view them. Neither needs a paid plan.',
  },
];

interface WorkspaceMember {
  email: string;
  initials: string;
  joined: string;
  role: 'Owner' | 'Admin' | 'User';
}

interface ExampleWorkspace {
  id: string;
  name: string;
  description: string;
  yourRole: 'Owner' | 'Admin';
  createdAt: string;
  members: WorkspaceMember[];
  pendingInvite?: {
    email: string;
    role: 'Admin' | 'User';
  };
}

const EXAMPLE_WORKSPACES: ExampleWorkspace[] = [
  {
    id: 'nordic',
    name: 'Nordic Roast',
    description: 'Campaign links, QR packaging and conversion tracking for Nordic Roast.',
    yourRole: 'Owner',
    createdAt: 'Feb 14, 2026',
    members: [
      { email: 'you@agency.example', initials: 'YO', joined: 'Feb 14, 2026', role: 'Owner' },
      { email: 'sara@agency.example', initials: 'SA', joined: 'Feb 15, 2026', role: 'Admin' },
      { email: 'henrik@nordicroast.example', initials: 'HE', joined: 'Feb 18, 2026', role: 'User' },
    ],
    pendingInvite: {
      email: 'marketing@nordicroast.example',
      role: 'User',
    },
  },
  {
    id: 'velvet',
    name: 'Velvet Studio',
    description: 'Seasonal lookbook campaigns and retail event QR links.',
    yourRole: 'Owner',
    createdAt: 'Mar 3, 2026',
    members: [
      { email: 'you@agency.example', initials: 'YO', joined: 'Mar 3, 2026', role: 'Owner' },
      { email: 'sara@agency.example', initials: 'SA', joined: 'Mar 4, 2026', role: 'Admin' },
      { email: 'claire@velvetstudio.example', initials: 'CL', joined: 'Mar 6, 2026', role: 'User' },
    ],
  },
  {
    id: 'kite',
    name: 'Kite Athletics',
    description: 'Paid social, partner links and app store routing rules.',
    yourRole: 'Owner',
    createdAt: 'Apr 9, 2026',
    members: [
      { email: 'you@agency.example', initials: 'YO', joined: 'Apr 9, 2026', role: 'Owner' },
      { email: 'marcus@agency.example', initials: 'MA', joined: 'Apr 10, 2026', role: 'Admin' },
      { email: 'nina@kite.example', initials: 'NI', joined: 'Apr 12, 2026', role: 'User' },
    ],
  },
];

const Agencies: React.FC = () => {
  const [activeId, setActiveId] = useState<string>(EXAMPLE_WORKSPACES[0].id);
  const activeWorkspace =
    EXAMPLE_WORKSPACES.find((w) => w.id === activeId) || EXAMPLE_WORKSPACES[0];

  return (
    <section id="agencies" className="agencies section">
      <div className="container">
        <span className="section-eyebrow">For agencies</span>
        <h2 className="section-title">Every client in their own space</h2>
        <p className="section-subtitle">
          Run links for all your clients from one account. Pro includes 10 workspaces and 10 custom domains.
        </p>

        <div className="agencies-preview" aria-label="Interactive workspaces preview">
          <div className="agencies-preview-topbar">
            <div className="agencies-topbar-switcher">
              <FolderIcon width={14} height={14} aria-hidden="true" />
              <span>{activeWorkspace.name}</span>
            </div>
            <span className="agencies-topbar-hint">
              Routes, domains and analytics stay scoped to this workspace
            </span>
            <span className="example-label">Example</span>
          </div>

          <div className="agencies-preview-body">
            <div className="agencies-workspaces-col">
              <p className="agencies-group-label">My Workspaces</p>
              <div className="agencies-ws-list" role="group" aria-label="Select workspace">
                {EXAMPLE_WORKSPACES.map((ws) => {
                  const isActive = ws.id === activeWorkspace.id;
                  return (
                    <button
                      key={ws.id}
                      type="button"
                      className={`agencies-ws-card${isActive ? ' is-active' : ''}`}
                      aria-pressed={isActive}
                      onClick={() => setActiveId(ws.id)}
                    >
                      <div className="agencies-ws-card-top">
                        <span className="agencies-ws-icon" aria-hidden="true">
                          <FolderIcon width={16} height={16} />
                        </span>
                        <div className="agencies-ws-info">
                          <div className="agencies-ws-name-row">
                            <span className="agencies-ws-name">{ws.name}</span>
                            <span className="agencies-badge">{ws.yourRole}</span>
                          </div>
                          <span className="agencies-ws-desc">{ws.description}</span>
                        </div>
                      </div>
                      <div className="agencies-ws-footer">
                        <span className="agencies-ws-meta">{ws.createdAt}</span>
                        <span className="agencies-ws-members-count">
                          <UsersIcon width={12} height={12} aria-hidden="true" />
                          {ws.members.length} members
                        </span>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="agencies-members-col">
              <div className="agencies-members-header">
                <p className="agencies-members-title">Members — {activeWorkspace.name}</p>
                <span className="agencies-members-note">
                  Admins manage links · Users view results
                </span>
              </div>

              <ul className="agencies-members-list">
                {activeWorkspace.members.map((member) => (
                  <li key={member.email} className="agencies-member-row">
                    <span className="agencies-member-avatar" aria-hidden="true">
                      {member.initials}
                    </span>
                    <div className="agencies-member-info">
                      <span className="agencies-member-email">{member.email}</span>
                      <span className="agencies-member-joined">Joined {member.joined}</span>
                    </div>
                    <span
                      className={`agencies-role-badge${
                        member.role === 'Owner'
                          ? ' is-owner'
                          : member.role === 'Admin'
                          ? ' is-admin'
                          : ' is-user'
                      }`}
                    >
                      {member.role}
                    </span>
                  </li>
                ))}
              </ul>

              {activeWorkspace.pendingInvite && (
                <div className="agencies-pending">
                  <p className="agencies-group-label">Pending invitations</p>
                  <div className="agencies-pending-row">
                    <div className="agencies-member-info">
                      <span className="agencies-member-email">
                        {activeWorkspace.pendingInvite.email}
                      </span>
                      <span className="agencies-member-joined">
                        Invited as {activeWorkspace.pendingInvite.role}
                      </span>
                    </div>
                    <span className="agencies-badge">Pending</span>
                  </div>
                </div>
              )}
            </div>
          </div>
        </div>

        <div className="agencies-grid">
          {POINTS.map((point) => (
            <div key={point.title} className="agencies-point">
              <div className="agencies-icon" aria-hidden="true">
                {point.icon}
              </div>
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
