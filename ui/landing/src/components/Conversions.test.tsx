import { fireEvent, render, screen, within } from '@testing-library/react';
import Conversions from './Conversions';

describe('Conversions', () => {
  afterEach(() => {
    delete window.__APP_ENV__;
  });

  it('is anchored at #conversions for the header nav link to target', () => {
    const { container } = render(<Conversions />);
    expect(container.querySelector('section#conversions')).not.toBeNull();
  });

  it('is marked as part of the paid plans', () => {
    render(<Conversions />);
    expect(screen.getByText(/included in pro and agency/i)).toBeInTheDocument();
  });

  it('covers the funnel, revenue less refunds, and the breakdowns', () => {
    const { container } = render(<Conversions />);
    expect(screen.getByRole('heading', { name: /a funnel from click to sale/i })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: /revenue per link, less refunds/i })).toBeInTheDocument();
    expect(container).toHaveTextContent(/by link, country, device and browser/i);
  });

  it('says how it is installed and links to the guide', () => {
    window.__APP_ENV__ = { REACT_APP_DOCS_URL: 'https://docs.example.com' };
    render(<Conversions />);
    expect(screen.getByText(/add a small script to your website or send events from your server/i)).toBeInTheDocument();
    expect(screen.getByRole('link', { name: /read the setup guide/i })).toHaveAttribute(
      'href',
      'https://docs.example.com/conversion-tracking/'
    );
  });

  it('has no guide link without a configured guide', () => {
    render(<Conversions />);
    expect(screen.getByText(/send events from your server\.$/i)).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: /read the setup guide/i })).toBeNull();
  });

  it('marks the illustration as an example', () => {
    render(<Conversions />);
    expect(within(screen.getByRole('figure')).getByText('Example')).toBeInTheDocument();
  });

  it('lets visitors switch device segments in the funnel preview', () => {
    render(<Conversions />);
    const figure = within(screen.getByRole('figure'));
    expect(figure.getByText('€3,038')).toBeInTheDocument();

    fireEvent.click(figure.getByRole('button', { name: 'Desktop' }));
    expect(figure.getByText('€2,288')).toBeInTheDocument();

    fireEvent.click(figure.getByRole('button', { name: 'Mobile' }));
    expect(figure.getByText('€750')).toBeInTheDocument();
  });
});
