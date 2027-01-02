import React, { useState } from 'react';
import './Agencies.css';
import Address from './Address';
import { FolderIcon, GlobeIcon, UsersIcon } from './Icons';
import SectionHead from './SectionHead';
import useIsNarrow from '../hooks/useIsNarrow';

const POINTS = [
  {
    icon: <FolderIcon width={18} height={18} />,
    title: 'A workspace for each client',
    text: 'Keep every client’s links and analytics apart, and switch between them from one account.',
  },
  {
    icon: <GlobeIcon width={18} height={18} />,
    title: 'Links on the client’s own domain',
    text: 'Your client points a domain at Shortas, and their links carry their brand instead of yours.',
  },
  {
    icon: <UsersIcon width={18} height={18} />,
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
    members: [
      { email: 'you@agency.example', initials: 'YO', joined: 'Apr 9, 2026', role: 'Owner' },
      { email: 'marcus@agency.example', initials: 'MA', joined: 'Apr 10, 2026', role: 'Admin' },
      { email: 'nina@kite.example', initials: 'NI', joined: 'Apr 12, 2026', role: 'User' },
    ],
  },
];

type View = 'members' | 'workspaces';

const Agencies: React.FC = () => {
  const isNarrow = useIsNarrow();
  // Phones have room for one list at a time
  const [view, setView] = useState<View>('members');
  const showWorkspaces = !isNarrow || view === 'workspaces';
  const showMembers = !isNarrow || view === 'members';
  const [activeId, setActiveId] = useState<string>(EXAMPLE_WORKSPACES[0].id);
  const activeWorkspace =
    EXAMPLE_WORKSPACES.find((w) => w.id === activeId) || EXAMPLE_WORKSPACES[0];

  return (
    <section id="agencies" className="agencies section">
      <div className="container">
        <SectionHead eyebrow="For agencies" title="Every client in their own space">
          Run links for all your clients from one account. The Agency plan includes 50 workspaces and 50 custom domains.{' '}
          <a href="#pricing" className="text-link">See pricing</a>
        </SectionHead>

        <figure className="agencies-preview" aria-label="Example client workspaces">
          <figcaption className="agencies-preview-head">
            <span className="agencies-current">
              <FolderIcon width={16} height={16} aria-hidden="true" />
              {activeWorkspace.name}
            </span>
            <span className="agencies-hint">Routes, domains and analytics stay scoped to this workspace</span>
            <span className="example-label">Example</span>
          </figcaption>

          {isNarrow && (
            <div className="view-switch" role="group" aria-label="Choose what the example shows">
              {(['members', 'workspaces'] as View[]).map((option) => (
                <button
                  key={option}
                  type="button"
                  className={`view-option${view === option ? ' is-active' : ''}`}
                  aria-pressed={view === option}
                  onClick={() => setView(option)}
                >
                  {option === 'members'
                    ? `Members (${activeWorkspace.members.length})`
                    : `Workspaces (${EXAMPLE_WORKSPACES.length})`}
                </button>
              ))}
            </div>
          )}

          <div className="agencies-preview-body">
            {showWorkspaces && (
              <div className="agencies-workspaces">
                <p className="small-label">Workspaces</p>
                <div className="agencies-ws-list" role="group" aria-label="Select workspace">
                  {EXAMPLE_WORKSPACES.map((ws) => {
                    const isActive = ws.id === activeWorkspace.id;
                    return (
                      <button
                        key={ws.id}
                        type="button"
                        className={`agencies-ws${isActive ? ' is-active' : ''}`}
                        aria-pressed={isActive}
                        onClick={() => setActiveId(ws.id)}
                      >
                        <span className="agencies-ws-top">
                          <span className="agencies-ws-name">{ws.name}</span>
                          <span className="agencies-ws-meta">
                            {ws.yourRole} · {ws.members.length} members
                          </span>
                        </span>
                        <span className="agencies-ws-desc">{ws.description}</span>
                      </button>
                    );
                  })}
                </div>
              </div>
            )}

            {showMembers && (
              <div className="agencies-members">
                {isNarrow && (
                  <div className="options" role="group" aria-label="Select workspace">
                    {EXAMPLE_WORKSPACES.map((ws) => (
                      <button
                        key={ws.id}
                        type="button"
                        className={`option${ws.id === activeWorkspace.id ? ' is-active' : ''}`}
                        aria-pressed={ws.id === activeWorkspace.id}
                        onClick={() => setActiveId(ws.id)}
                      >
                        {ws.name}
                      </button>
                    ))}
                  </div>
                )}

                <div className="agencies-members-head">
                  <p className="agencies-members-title">Members — {activeWorkspace.name}</p>
                  <span className="agencies-members-note">Admins manage links · Users view results</span>
                </div>

                <ul className="agencies-members-list">
                  {activeWorkspace.members.map((member) => (
                    <li key={member.email} className="agencies-member">
                      <span className="agencies-member-avatar" aria-hidden="true">
                        {member.initials}
                      </span>
                      <div>
                        <span className="agencies-member-email">
                          <Address>{member.email}</Address>
                        </span>
                        <span className="agencies-member-joined">Joined {member.joined}</span>
                      </div>
                      <span className={`agencies-role is-${member.role.toLowerCase()}`}>{member.role}</span>
                    </li>
                  ))}
                </ul>

                {activeWorkspace.pendingInvite && (
                  <div className="agencies-pending">
                    <p className="small-label">Pending invitation</p>
                    <div className="agencies-member">
                      <div>
                        <span className="agencies-member-email">
                          <Address>{activeWorkspace.pendingInvite.email}</Address>
                        </span>
                        <span className="agencies-member-joined">
                          Invited as {activeWorkspace.pendingInvite.role}
                        </span>
                      </div>
                      <span className="agencies-role is-pending">Pending</span>
                    </div>
                  </div>
                )}
              </div>
            )}
          </div>
        </figure>

        <div className="agencies-points">
          {POINTS.map((point) => (
            <div key={point.title} className="agencies-point">
              <h3>
                <span className="agencies-point-icon" aria-hidden="true">{point.icon}</span>
                {point.title}
              </h3>
              <p>{point.text}</p>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
};

export default Agencies;
