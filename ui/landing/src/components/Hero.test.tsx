import { render, screen, within } from '@testing-library/react';
import Hero from './Hero';

describe('Hero', () => {
  afterEach(() => {
    delete window.__APP_ENV__;
  });

  it('leads with knowing which links bring in sales', () => {
    const { container } = render(<Hero />);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Know which links bring in sales');
    expect(container).not.toHaveTextContent(/rust|deploy|self-host/i);
  });

  it('sends visitors to the dashboard or to pricing', () => {
    window.__APP_ENV__ = { REACT_APP_DASHBOARD_URL: 'https://app.example.com' };
    render(<Hero />);
    expect(screen.getByRole('link', { name: 'Start free' })).toHaveAttribute('href', 'https://app.example.com');
    expect(screen.getByRole('link', { name: 'See pricing' })).toHaveAttribute('href', '#pricing');
  });

  it('says that conversion tracking is part of Pro', () => {
    render(<Hero />);
    expect(screen.getByText(/conversion tracking is included in pro/i)).toBeInTheDocument();
  });

  it('shows a branded link with its figures, marked as an example', () => {
    render(<Hero />);
    const report = within(screen.getByRole('figure'));
    expect(report.getByText('Example')).toBeInTheDocument();
    expect(report.getAllByText('go.yourbrand.com').length).toBeGreaterThan(0);
    ['Clicks', 'Conversions', 'Revenue'].forEach((label) =>
      expect(report.getAllByText(label).length).toBeGreaterThan(0)
    );
  });

  it('is anchored at #top for the header logo link to target', () => {
    const { container } = render(<Hero />);
    expect(container.querySelector('section#top')).not.toBeNull();
  });
});
