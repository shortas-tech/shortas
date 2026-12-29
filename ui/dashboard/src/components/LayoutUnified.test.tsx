import type { Mock } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { MemoryRouter, useLocation } from 'react-router-dom';
import Layout from './LayoutUnified';
import { logout, getUserInfo } from '../config/auth';

vi.mock('../config/auth', () => ({
  logout: vi.fn(),
  getUserInfo: vi.fn(),
}));

const mockToggleTheme = vi.fn();
let mockTheme = 'light';

vi.mock('../contexts/ThemeContext', () => ({
  useTheme: () => ({ theme: mockTheme, toggleTheme: mockToggleTheme }),
}));

const mockSetCurrentWorkspaceId = vi.fn();
let mockWorkspaceState: any = {
  workspaces: [],
  currentWorkspaceId: null,
  setCurrentWorkspaceId: mockSetCurrentWorkspaceId,
  refreshWorkspaces: vi.fn(),
};

vi.mock('../contexts/WorkspaceContext', () => ({
  useWorkspace: () => mockWorkspaceState,
}));

vi.mock('./NotificationBell', () => ({
  __esModule: true,
  default: () => <div data-testid="notification-bell" />,
}));

function LocationProbe() {
  const location = useLocation();
  return <div data-testid="current-path">{location.pathname}</div>;
}

function renderLayout(initialPath = '/dashboard') {
  return render(
    <MemoryRouter initialEntries={[initialPath]}>
      <Layout>
        <div>page content</div>
      </Layout>
      <LocationProbe />
    </MemoryRouter>
  );
}

describe('LayoutUnified', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockTheme = 'light';
    mockWorkspaceState = {
      workspaces: [],
      currentWorkspaceId: null,
      setCurrentWorkspaceId: mockSetCurrentWorkspaceId,
      refreshWorkspaces: vi.fn(),
    };
    (getUserInfo as Mock).mockReturnValue({ username: 'jane', email: 'jane@example.com' });
  });

  it('shows the "shortas." wordmark in a logo link named "Shortas"', () => {
    renderLayout();
    const logo = screen.getByRole('link', { name: 'Shortas' });
    expect(logo).toHaveAttribute('href', '/dashboard');
    expect(logo).toHaveTextContent('shortas.');
    expect(logo).not.toHaveTextContent('SHORTAS');
  });

  it('highlights the active nav item for the current route', () => {
    renderLayout('/domains');
    expect(screen.getByRole('link', { name: /domains/i }).className).toContain('active');
    expect(screen.getByRole('link', { name: /routes/i }).className).not.toContain('active');
  });

  it('highlights Conversions on its subpages', () => {
    renderLayout('/conversions/c1/edit');
    expect(screen.getByRole('link', { name: /conversions/i }).className).toContain('active');
  });

  it('marks Conversions locked only when the Owner\'s plan lacks them', () => {
    const owner = (conversions: boolean) => ({
      workspace_id: 'w', suspended: false, member_usage: { used: 0, suspended: 0 },
      entitlements: { plan_key: 'x', values: { conversions } },
    });
    mockWorkspaceState = { ...mockWorkspaceState, entitlements: owner(false) };
    const { unmount } = renderLayout();
    expect(screen.getByTestId('plan-lock-conversions')).toBeInTheDocument();
    unmount();

    mockWorkspaceState = { ...mockWorkspaceState, entitlements: owner(true) };
    renderLayout();
    expect(screen.queryByTestId('plan-lock-conversions')).toBeNull();
  });

  it("marks AI assistants locked only when the user's own plan lacks MCP", () => {
    const user = (mcp: boolean) => ({
      plan: { key: 'x', name: 'X' },
      entitlements: { plan_key: 'x', values: { mcp } },
      usage: {},
    });
    mockWorkspaceState = { ...mockWorkspaceState, plan: user(false) };
    const { unmount } = renderLayout();
    expect(screen.getByRole('link', { name: /ai assistants/i })).toHaveAttribute('href', '/ai');
    expect(screen.getByTestId('plan-lock-mcp')).toBeInTheDocument();
    unmount();

    mockWorkspaceState = { ...mockWorkspaceState, plan: user(true) };
    renderLayout();
    expect(screen.queryByTestId('plan-lock-mcp')).toBeNull();
  });

  it("marks API keys locked only when the Owner's plan lacks the API", () => {
    const owner = (api: boolean) => ({
      workspace_id: 'w', suspended: false, member_usage: { used: 0, suspended: 0 },
      entitlements: { plan_key: 'x', values: { api } },
    });
    mockWorkspaceState = { ...mockWorkspaceState, entitlements: owner(false) };
    const { unmount } = renderLayout();
    expect(screen.getByRole('link', { name: /api keys/i })).toHaveAttribute('href', '/api-keys');
    expect(screen.getByTestId('plan-lock-api')).toBeInTheDocument();
    unmount();

    mockWorkspaceState = { ...mockWorkspaceState, entitlements: owner(true) };
    renderLayout();
    expect(screen.queryByTestId('plan-lock-api')).toBeNull();
  });

  it('renders the page content passed as children', () => {
    renderLayout();
    expect(screen.getByText('page content')).toBeInTheDocument();
  });

  it("shows the user's email in the account menu trigger", () => {
    renderLayout();
    expect(screen.getByText('jane@example.com')).toBeInTheDocument();
  });

  it("keeps the user's email in the account button's accessible name (label is hidden on mobile)", () => {
    renderLayout();
    const btn = screen.getByRole('button', { name: /account menu: jane@example.com/i });
    expect(btn).toHaveClass('topbar-user-btn');
    expect(screen.getByText('jane@example.com')).toHaveClass('topbar-user-label');
  });

  it('falls back to username when no email is available', () => {
    (getUserInfo as Mock).mockReturnValue({ username: 'jane' });
    renderLayout();
    expect(screen.getByText('jane')).toBeInTheDocument();
  });

  it("falls back to 'User' when neither email nor username is available", () => {
    (getUserInfo as Mock).mockReturnValue({});
    renderLayout();
    expect(screen.getAllByText('User').length).toBeGreaterThan(0);
  });

  it('shows only the email in the user menu when there is no name', () => {
    (getUserInfo as Mock).mockReturnValue({ sub: 'u3', email: 'ana@example.com' });
    const { container } = renderLayout();
    fireEvent.click(screen.getByRole('button', { name: /account menu/i }));
    expect(container.querySelector('.app-user-menu-header')?.textContent).toBe('ana@example.com');
    expect(container.querySelector('.topbar-user-avatar')).toHaveTextContent('A');
  });

  it('opens the user menu and navigates to settings, closing the menu', () => {
    renderLayout();
    fireEvent.click(screen.getByRole('button', { name: /jane@example.com/i }));
    expect(screen.getByRole('button', { name: /^Settings$/i })).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /^Settings$/i }));
    expect(screen.getByTestId('current-path')).toHaveTextContent('/settings');
    expect(screen.queryByRole('button', { name: /^Settings$/i })).not.toBeInTheDocument();
  });

  it('logs out and closes the user menu when Logout is clicked', () => {
    renderLayout();
    fireEvent.click(screen.getByRole('button', { name: /jane@example.com/i }));
    fireEvent.click(screen.getByRole('button', { name: /logout/i }));

    expect(logout).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole('button', { name: /logout/i })).not.toBeInTheDocument();
  });

  it('closes the user menu when clicking outside', () => {
    renderLayout();
    fireEvent.click(screen.getByRole('button', { name: /jane@example.com/i }));
    expect(screen.getByRole('button', { name: /logout/i })).toBeInTheDocument();

    fireEvent.mouseDown(screen.getByText('page content'));
    expect(screen.queryByRole('button', { name: /logout/i })).not.toBeInTheDocument();
  });

  it('toggles the theme and reflects the current theme in the sidebar label', () => {
    renderLayout();
    expect(screen.getByText('Dark mode')).toBeInTheDocument();

    fireEvent.click(screen.getByTitle('Switch to dark theme'));
    expect(mockToggleTheme).toHaveBeenCalledTimes(1);
  });

  it('shows "Light mode" when the current theme is dark', () => {
    mockTheme = 'dark';
    renderLayout();
    expect(screen.getByText('Light mode')).toBeInTheDocument();
  });

  it('groups owned workspaces under "My Workspaces" and shared ones under "Shared with Me", labeling Member as User', () => {
    mockWorkspaceState.workspaces = [
      { id: 'w1', name: 'Personal', user_role: 'Owner' },
      { id: 'w2', name: 'Acme', user_role: 'Member' },
      { id: 'w3', name: 'Beta', user_role: 'Admin' },
    ];
    mockWorkspaceState.currentWorkspaceId = 'w1';
    renderLayout();

    fireEvent.click(screen.getByRole('button', { name: /personal/i }));
    expect(screen.getByText('My Workspaces')).toBeInTheDocument();
    expect(screen.getByText('Shared with Me')).toBeInTheDocument();
    expect(screen.getByText('Acme (User)')).toBeInTheDocument();
    expect(screen.getByText('Beta (Admin)')).toBeInTheDocument();
  });

  it('selecting a workspace calls setCurrentWorkspaceId', () => {
    mockWorkspaceState.workspaces = [
      { id: 'w1', name: 'Personal', user_role: 'Owner' },
      { id: 'w2', name: 'Acme', user_role: 'Member' },
    ];
    mockWorkspaceState.currentWorkspaceId = 'w1';
    renderLayout();

    fireEvent.click(screen.getByRole('button', { name: /personal/i }));
    fireEvent.click(screen.getByText('Acme (User)'));
    expect(mockSetCurrentWorkspaceId).toHaveBeenCalledWith('w2');
  });

  describe('keyboard shortcuts', () => {
    it('Alt+1 through Alt+5 navigate to the corresponding nav route', () => {
      renderLayout();
      fireEvent.keyDown(document, { key: '3', altKey: true });
      expect(screen.getByTestId('current-path')).toHaveTextContent('/domains');
    });

    it('Alt+6 navigates to settings', () => {
      renderLayout();
      fireEvent.keyDown(document, { key: '6', altKey: true });
      expect(screen.getByTestId('current-path')).toHaveTextContent('/settings');
    });

    it('Alt+7 navigates to conversions', () => {
      renderLayout();
      fireEvent.keyDown(document, { key: '7', altKey: true });
      expect(screen.getByTestId('current-path')).toHaveTextContent('/conversions');
    });

    it('Alt+8 navigates to AI assistants', () => {
      renderLayout();
      fireEvent.keyDown(document, { key: '8', altKey: true });
      expect(screen.getByTestId('current-path')).toHaveTextContent('/ai');
    });

    it('Alt+9 navigates to API keys', () => {
      renderLayout();
      fireEvent.keyDown(document, { key: '9', altKey: true });
      expect(screen.getByTestId('current-path')).toHaveTextContent('/api-keys');
    });

    it('ignores Alt+number shortcuts while an input is focused', () => {
      renderLayout();
      const input = document.createElement('input');
      document.body.appendChild(input);
      input.focus();

      fireEvent.keyDown(document, { key: '3', altKey: true });
      expect(screen.getByTestId('current-path')).toHaveTextContent('/dashboard');

      document.body.removeChild(input);
    });

    it('"?" opens the shortcuts help dialog', () => {
      renderLayout();
      expect(screen.queryByRole('dialog', { name: /keyboard shortcuts/i })).not.toBeInTheDocument();

      fireEvent.keyDown(document, { key: '?' });
      expect(screen.getByRole('dialog', { name: /keyboard shortcuts/i })).toBeInTheDocument();
    });

    it('does not open the shortcuts dialog via "?" while an input is focused', () => {
      renderLayout();
      const input = document.createElement('input');
      document.body.appendChild(input);
      input.focus();

      fireEvent.keyDown(document, { key: '?' });
      expect(screen.queryByRole('dialog', { name: /keyboard shortcuts/i })).not.toBeInTheDocument();

      document.body.removeChild(input);
    });

    it('Escape closes the shortcuts dialog when open', () => {
      renderLayout();
      fireEvent.keyDown(document, { key: '?' });
      expect(screen.getByRole('dialog', { name: /keyboard shortcuts/i })).toBeInTheDocument();

      fireEvent.keyDown(document, { key: 'Escape' });
      expect(screen.queryByRole('dialog', { name: /keyboard shortcuts/i })).not.toBeInTheDocument();
    });

    it('Escape closes the user menu when the shortcuts dialog is not open', () => {
      renderLayout();
      fireEvent.click(screen.getByRole('button', { name: /jane@example.com/i }));
      expect(screen.getByRole('button', { name: /logout/i })).toBeInTheDocument();

      fireEvent.keyDown(document, { key: 'Escape' });
      expect(screen.queryByRole('button', { name: /logout/i })).not.toBeInTheDocument();
    });
  });

  describe('shortcuts help dialog', () => {
    it('opens via the sidebar Shortcuts button and closes via the Close button', () => {
      renderLayout();
      fireEvent.click(screen.getByTitle('Keyboard shortcuts (?)'));
      expect(screen.getByRole('dialog', { name: /keyboard shortcuts/i })).toBeInTheDocument();

      fireEvent.click(screen.getByRole('button', { name: /^close$/i }));
      expect(screen.queryByRole('dialog', { name: /keyboard shortcuts/i })).not.toBeInTheDocument();
    });

    it('closes when clicking the overlay but not the panel itself', () => {
      renderLayout();
      fireEvent.click(screen.getByTitle('Keyboard shortcuts (?)'));
      const dialog = screen.getByRole('dialog', { name: /keyboard shortcuts/i });

      fireEvent.click(screen.getByRole('heading', { name: 'Keyboard shortcuts' }));
      expect(screen.getByRole('dialog', { name: /keyboard shortcuts/i })).toBeInTheDocument();

      fireEvent.click(dialog.parentElement as HTMLElement);
      expect(screen.queryByRole('dialog', { name: /keyboard shortcuts/i })).not.toBeInTheDocument();
    });
  });

  describe('mobile navigation drawer', () => {
    const menuButton = () => screen.getByRole('button', { name: /open navigation/i });
    const sidebar = () => document.getElementById('app-sidebar') as HTMLElement;

    afterEach(() => {
      document.body.classList.remove('nav-drawer-open');
    });

    it('renders a menu button that controls the sidebar, closed by default', () => {
      renderLayout();
      expect(menuButton()).toHaveAttribute('aria-expanded', 'false');
      expect(menuButton()).toHaveAttribute('aria-controls', 'app-sidebar');
      expect(sidebar().className).not.toContain('is-open');
      expect(screen.queryByTestId('nav-backdrop')).not.toBeInTheDocument();
    });

    it('opens the drawer when the menu button is clicked', () => {
      renderLayout();
      fireEvent.click(menuButton());
      expect(menuButton()).toHaveAttribute('aria-expanded', 'true');
      expect(sidebar().className).toContain('is-open');
      expect(screen.getByTestId('nav-backdrop')).toBeInTheDocument();
    });

    it('closes the drawer when the backdrop is clicked', () => {
      renderLayout();
      fireEvent.click(menuButton());
      fireEvent.click(screen.getByTestId('nav-backdrop'));
      expect(menuButton()).toHaveAttribute('aria-expanded', 'false');
      expect(sidebar().className).not.toContain('is-open');
    });

    it('closes the drawer via its close button', () => {
      renderLayout();
      fireEvent.click(menuButton());
      fireEvent.click(screen.getByRole('button', { name: /close navigation/i }));
      expect(sidebar().className).not.toContain('is-open');
    });

    it('closes the drawer when navigating to another page', () => {
      renderLayout('/dashboard');
      fireEvent.click(menuButton());
      fireEvent.click(screen.getByRole('link', { name: /routes/i }));
      expect(screen.getByTestId('current-path')).toHaveTextContent('/routes');
      expect(sidebar().className).not.toContain('is-open');
    });

    it('closes the drawer on Escape', () => {
      renderLayout();
      fireEvent.click(menuButton());
      fireEvent.keyDown(document, { key: 'Escape' });
      expect(sidebar().className).not.toContain('is-open');
    });

    it('Escape closes the shortcuts dialog before the drawer', () => {
      renderLayout();
      fireEvent.click(menuButton());
      fireEvent.keyDown(document, { key: '?' });
      fireEvent.keyDown(document, { key: 'Escape' });
      expect(screen.queryByRole('dialog', { name: /keyboard shortcuts/i })).not.toBeInTheDocument();
      expect(sidebar().className).toContain('is-open');

      fireEvent.keyDown(document, { key: 'Escape' });
      expect(sidebar().className).not.toContain('is-open');
    });

    it('locks body scroll while open and releases it on close', () => {
      renderLayout();
      expect(document.body).not.toHaveClass('nav-drawer-open');
      fireEvent.click(menuButton());
      expect(document.body).toHaveClass('nav-drawer-open');
      fireEvent.click(screen.getByTestId('nav-backdrop'));
      expect(document.body).not.toHaveClass('nav-drawer-open');
    });

    it('releases the body scroll lock when unmounted while open', () => {
      const { unmount } = renderLayout();
      fireEvent.click(menuButton());
      expect(document.body).toHaveClass('nav-drawer-open');
      unmount();
      expect(document.body).not.toHaveClass('nav-drawer-open');
    });

    it('marks the Shortcuts entry so it can be hidden on narrow viewports', () => {
      renderLayout();
      expect(screen.getByTitle('Keyboard shortcuts (?)')).toHaveClass('sidebar-shortcuts-item');
    });
  });
});
