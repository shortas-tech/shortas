import { fireEvent, render, screen } from '@testing-library/react';
import AiAssistants from './AiAssistants';

describe('AiAssistants', () => {
  afterEach(() => {
    delete window.__APP_ENV__;
  });

  it('renders the section heading, anchored at #ai for the header nav link', () => {
    const { container } = render(<AiAssistants />);
    expect(screen.getByRole('heading', { name: /manage your links by asking/i })).toBeInTheDocument();
    expect(container.querySelector('section#ai')).not.toBeNull();
  });

  it("links to the dashboard's AI assistants page", () => {
    window.__APP_ENV__ = { REACT_APP_DASHBOARD_URL: 'https://app.example.com/' };
    render(<AiAssistants />);
    expect(screen.getByRole('link', { name: /connect an assistant/i })).toHaveAttribute('href', 'https://app.example.com/ai');
  });

  it('links to the MCP guide with safe external attributes', () => {
    render(<AiAssistants />);
    const guide = screen.getByRole('link', { name: /read the guide/i });
    expect(guide).toHaveAttribute('href', 'https://shortas.work/api/mcp');
    expect(guide).toHaveAttribute('rel', 'noopener noreferrer');
  });

  it('is marked as part of Pro, with the conversation marked as an example', () => {
    render(<AiAssistants />);
    expect(screen.getByText(/included in the pro plan/i)).toBeInTheDocument();
    const chat = screen.getByRole('figure');
    expect(chat).toHaveTextContent('Example');
    expect(chat).toHaveTextContent('go.yourbrand.com/app');
    expect(chat).not.toHaveTextContent('shortas.work');
  });

  it('lists the supported assistants', () => {
    render(<AiAssistants />);
    ['Claude', 'Claude Code', 'Cursor', 'VS Code'].forEach((name) => {
      expect(screen.getByText(name, { selector: 'li' })).toBeInTheDocument();
    });
  });

  it('lets visitors switch between example AI prompts', () => {
    render(<AiAssistants />);
    fireEvent.click(screen.getByRole('button', { name: 'Bulk create' }));
    expect(screen.getByRole('figure')).toHaveTextContent('shortas · create_links');
  });
});
