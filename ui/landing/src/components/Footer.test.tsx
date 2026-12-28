import { render, screen, within } from '@testing-library/react';
import Footer from './Footer';
import { GUIDE_PAGES } from '../config/links';
import legalPages from 'virtual:legal-pages';

vi.mock('virtual:legal-pages', () => ({ default: [] }));

describe('Footer', () => {
  const { published } = GUIDE_PAGES.aiAssistants;

  afterEach(() => {
    GUIDE_PAGES.aiAssistants.published = published;
    delete window.__APP_ENV__;
    legalPages.length = 0;
  });

  it('renders the current year in the copyright line', () => {
    render(<Footer />);
    const year = new Date().getFullYear().toString();
    expect(screen.getByText(new RegExp(`© ${year} Shortas`))).toBeInTheDocument();
  });

  it('shows the brand mark and "shortas." in a heading named "Shortas"', () => {
    render(<Footer />);
    const brand = screen.getByRole('heading', { name: 'Shortas' });
    expect(brand.querySelector('svg[aria-hidden="true"]')).toBeInTheDocument();
    expect(brand).toHaveTextContent('shortas.');
  });

  it('groups links by product, contact and documentation', () => {
    window.__APP_ENV__ = { REACT_APP_DOCS_URL: 'https://docs.example.com' };
    render(<Footer />);
    ['Product', 'Contact', 'Documentation'].forEach((name) =>
      expect(screen.getByRole('heading', { name })).toBeInTheDocument()
    );
  });

  const documentationLinks = () => {
    const section = screen.getByRole('heading', { name: 'Documentation' }).parentElement as HTMLElement;
    return within(section)
      .getAllByRole('link')
      .map((link) => [link.textContent, link.getAttribute('href')]);
  };

  it('links only to customer pages of the guide', () => {
    GUIDE_PAGES.aiAssistants.published = true;
    window.__APP_ENV__ = { REACT_APP_DOCS_URL: 'https://docs.example.com' };
    render(<Footer />);
    expect(documentationLinks()).toEqual([
      ['Set up conversion tracking', 'https://docs.example.com/conversion-tracking/'],
      ['Connect an AI assistant', 'https://docs.example.com/ai-assistants/'],
      ['Use the API', 'https://docs.example.com/api/'],
    ]);
  });

  it('leaves out the AI assistants page while it is not published', () => {
    GUIDE_PAGES.aiAssistants.published = false;
    window.__APP_ENV__ = { REACT_APP_DOCS_URL: 'https://docs.example.com' };
    render(<Footer />);
    expect(documentationLinks().map(([label]) => label)).toEqual(['Set up conversion tracking', 'Use the API']);
  });

  it('has no documentation group without a configured guide', () => {
    render(<Footer />);
    expect(screen.queryByRole('heading', { name: 'Documentation' })).toBeNull();
  });

  it('shows the configured sales address as an email link', () => {
    window.__APP_ENV__ = { REACT_APP_SALES_EMAIL: 'hello@example.com' };
    render(<Footer />);
    expect(screen.getByRole('link', { name: 'hello@example.com' })).toHaveAttribute('href', 'mailto:hello@example.com');
  });

  it('links to the published policies', () => {
    legalPages.push({ path: '/terms/', label: 'Terms' }, { path: '/privacy/', label: 'Privacy' });
    render(<Footer />);
    const section = screen.getByRole('heading', { name: 'Legal' }).parentElement as HTMLElement;
    expect(within(section).getAllByRole('link').map((link) => link.getAttribute('href'))).toEqual(['/terms/', '/privacy/']);
  });

  it('has no group for policies while they are drafts', () => {
    render(<Footer />);
    expect(screen.queryByRole('heading', { name: 'Legal' })).toBeNull();
  });
});
