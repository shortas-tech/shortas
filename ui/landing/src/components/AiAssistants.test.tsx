import { fireEvent, render, screen } from '@testing-library/react';
import AiAssistants from './AiAssistants';
import { GUIDE_PAGES } from '../config/links';

describe('AiAssistants', () => {
  const { published } = GUIDE_PAGES.aiAssistants;

  afterEach(() => {
    GUIDE_PAGES.aiAssistants.published = published;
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

  it('links to its guide page with safe external attributes', () => {
    GUIDE_PAGES.aiAssistants.published = true;
    window.__APP_ENV__ = { REACT_APP_DOCS_URL: 'https://docs.example.com' };
    render(<AiAssistants />);
    const guide = screen.getByRole('link', { name: /read the guide/i });
    expect(guide).toHaveAttribute('href', 'https://docs.example.com/ai-assistants/');
    expect(guide).toHaveAttribute('rel', 'noopener noreferrer');
  });

  it('has no guide link while its page is not published', () => {
    GUIDE_PAGES.aiAssistants.published = false;
    window.__APP_ENV__ = { REACT_APP_DOCS_URL: 'https://docs.example.com' };
    render(<AiAssistants />);
    expect(screen.queryByRole('link', { name: /read the guide/i })).toBeNull();
  });

  it('has no guide link without a configured guide', () => {
    GUIDE_PAGES.aiAssistants.published = true;
    render(<AiAssistants />);
    expect(screen.queryByRole('link', { name: /read the guide/i })).toBeNull();
  });

  it('is marked as part of the paid plans, with the conversation marked as an example', () => {
    render(<AiAssistants />);
    expect(screen.getByText(/included in pro and agency/i)).toBeInTheDocument();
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
