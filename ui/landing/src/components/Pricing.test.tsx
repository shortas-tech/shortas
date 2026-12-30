import { render, screen, within } from '@testing-library/react';
import Pricing from './Pricing';

const card = (name: string) =>
  screen.getByRole('article', { name }) as HTMLElement;

describe('Pricing', () => {
  afterEach(() => {
    delete window.__APP_ENV__;
  });

  it('renders the section at the #pricing anchor', () => {
    const { container } = render(<Pricing />);
    expect(container.querySelector('section#pricing')).toBeInTheDocument();
  });

  it('shows Free, Pro, Agency and Dedicated in that order', () => {
    render(<Pricing />);
    const names = screen.getAllByRole('heading', { level: 3 }).map((h) => h.textContent);
    expect(names).toEqual(['Free', 'Pro', 'Agency', 'Dedicated']);
  });

  it('shows the Free plan price and limits', () => {
    render(<Pricing />);
    const free = within(card('Free'));
    expect(screen.getByTestId('pricing-free-price')).toHaveTextContent('0 EUR');
    ['50 links', '10,000 clicks per month', '1 custom domain', '1 workspace, 2 members'].forEach((text) =>
      expect(free.getByText(text)).toBeInTheDocument()
    );
    expect(free.getByText('Conversion tracking').closest('li')).toHaveClass('pricing-item-excluded');
    expect(free.getByText('MCP server for AI assistants').closest('li')).toHaveClass('pricing-item-excluded');
    expect(free.getByText('API access for your own programs').closest('li')).toHaveClass('pricing-item-excluded');
  });

  it('shows the Pro plan price and limits', () => {
    render(<Pricing />);
    const pro = within(card('Pro'));
    expect(screen.getByTestId('pricing-pro-price')).toHaveTextContent('9 EUR / month');
    ['1,000 links', '100,000 clicks per month', '3 custom domains', '3 workspaces, 10 members each'].forEach((text) =>
      expect(pro.getByText(text)).toBeInTheDocument()
    );
    expect(pro.getByText('Conversion tracking').closest('li')).not.toHaveClass('pricing-item-excluded');
    expect(pro.getByText('MCP server for AI assistants').closest('li')).not.toHaveClass('pricing-item-excluded');
    expect(pro.getByText('API access for your own programs').closest('li')).not.toHaveClass('pricing-item-excluded');
  });

  it('shows the Agency plan price and limits', () => {
    render(<Pricing />);
    const agency = within(card('Agency'));
    expect(screen.getByTestId('pricing-agency-price')).toHaveTextContent('49 EUR / month');
    ['10,000 links', '1,000,000 clicks per month', '50 custom domains', '50 workspaces, 50 members each'].forEach((text) =>
      expect(agency.getByText(text)).toBeInTheDocument()
    );
    expect(agency.getByText('Conversion tracking').closest('li')).not.toHaveClass('pricing-item-excluded');
    expect(agency.getByText('MCP server for AI assistants').closest('li')).not.toHaveClass('pricing-item-excluded');
    expect(agency.getByText('API access for your own programs').closest('li')).not.toHaveClass('pricing-item-excluded');
  });

  it('sends Agency to the dashboard with an upgrade intent', () => {
    window.__APP_ENV__ = { REACT_APP_DASHBOARD_URL: 'https://app.example.com/' };
    render(<Pricing />);
    expect(within(card('Agency')).getByRole('link', { name: 'Get Agency' })).toHaveAttribute('href', 'https://app.example.com/?upgrade=agency');
  });

  it('shows custom pricing for Dedicated', () => {
    render(<Pricing />);
    expect(screen.getByTestId('pricing-dedicated-price')).toHaveTextContent('Custom pricing');
  });

  it('sends Free to the register form and Pro to the dashboard with an upgrade intent', () => {
    window.__APP_ENV__ = { REACT_APP_DASHBOARD_URL: 'https://app.example.com' };
    render(<Pricing />);
    expect(within(card('Free')).getByRole('link', { name: 'Get started' })).toHaveAttribute('href', 'https://app.example.com/signup');
    expect(within(card('Pro')).getByRole('link', { name: 'Get Pro' })).toHaveAttribute('href', 'https://app.example.com/?upgrade=pro');
    expect(within(card('Pro')).queryByRole('link', { name: 'Start free' })).toBeNull();
  });

  it('builds the Pro link from a dashboard URL with a trailing slash', () => {
    window.__APP_ENV__ = { REACT_APP_DASHBOARD_URL: 'https://app.example.com/' };
    render(<Pricing />);
    expect(within(card('Pro')).getByRole('link', { name: 'Get Pro' })).toHaveAttribute('href', 'https://app.example.com/?upgrade=pro');
  });

  it('takes no payment details on the landing page', () => {
    render(<Pricing />);
    expect(screen.queryByRole('textbox')).toBeNull();
    expect(screen.queryByRole('spinbutton')).toBeNull();
    expect(screen.queryByLabelText(/card|payment/i)).toBeNull();
  });

  it('opens an email to the default sales address', () => {
    render(<Pricing />);
    const dedicated = within(card('Dedicated'));
    expect(dedicated.getByRole('link', { name: 'Contact sales' })).toHaveAttribute(
      'href',
      'mailto:sales@shortas.com?subject=Shortas%20Dedicated%20instance'
    );
    expect(dedicated.getByText('sales@shortas.com')).toBeInTheDocument();
  });

  it('uses a configured sales address instead of the default', () => {
    window.__APP_ENV__ = { REACT_APP_SALES_EMAIL: 'hello@example.com' };
    render(<Pricing />);
    const dedicated = within(card('Dedicated'));
    expect(dedicated.getByRole('link', { name: 'Contact sales' })).toHaveAttribute(
      'href',
      'mailto:hello@example.com?subject=Shortas%20Dedicated%20instance'
    );
    expect(dedicated.getByText('hello@example.com')).toBeInTheDocument();
    expect(screen.queryByText('sales@shortas.com')).not.toBeInTheDocument();
  });

  it('marks only Pro as most popular', () => {
    render(<Pricing />);
    const badges = screen.getAllByText('Most popular');
    expect(badges).toHaveLength(1);
    expect(card('Pro')).toContainElement(badges[0]);
  });

  it('offers no checkout', () => {
    render(<Pricing />);
    expect(screen.queryByRole('form')).not.toBeInTheDocument();
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument();
  });
});
