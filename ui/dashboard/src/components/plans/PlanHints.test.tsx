import { render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { AnalyticsPausedPanel, OWNER_UPGRADES, UpgradeHint } from './PlanHints';

let mockState: any = {};
vi.mock('../../contexts/WorkspaceContext', () => ({ useWorkspace: () => mockState }));

const inWorkspaceAs = (userRole: string) => {
  mockState = { workspaces: [{ id: 'ws1', name: 'w', user_role: userRole }], currentWorkspaceId: 'ws1' };
};
const renderIn = (ui: React.ReactElement) => render(<MemoryRouter>{ui}</MemoryRouter>);
const upgradeLink = () => screen.queryByRole('link', { name: 'Upgrade your plan' });

describe('upgrade hints and who can upgrade', () => {
  it("doesn't send a member to their own plan for the Owner's conversions", () => {
    inWorkspaceAs('Member');
    renderIn(<UpgradeHint entitlement="conversions" />);
    expect(upgradeLink()).toBeNull();
    expect(screen.getByRole('note')).toHaveTextContent(OWNER_UPGRADES);
  });

  it('links the Owner to their plan', () => {
    inWorkspaceAs('Owner');
    renderIn(<UpgradeHint entitlement="conversions" />);
    expect(upgradeLink()).toHaveAttribute('href', '/settings#plan');
  });

  it("links a member to their own plan for their own entitlements", () => {
    inWorkspaceAs('Admin');
    renderIn(<UpgradeHint entitlement="custom_domains" />);
    expect(upgradeLink()).toBeInTheDocument();
  });

  it('follows an explicit owner flag for another workspace', () => {
    inWorkspaceAs('Owner');
    renderIn(<UpgradeHint entitlement="workspace_members" viewerIsOwner={false} />);
    expect(upgradeLink()).toBeNull();
  });

  it('shows no upgrade button to a member when analytics are paused', () => {
    inWorkspaceAs('Member');
    renderIn(<AnalyticsPausedPanel pause={{ limit: 10, used: 12, resetsAt: null }} />);
    expect(upgradeLink()).toBeNull();
    expect(screen.getByTestId('analytics-paused')).toHaveTextContent(OWNER_UPGRADES);
  });
});
