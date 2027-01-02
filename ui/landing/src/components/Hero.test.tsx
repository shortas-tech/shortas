import { fireEvent, render, screen, within } from '@testing-library/react';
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
    expect(screen.getByRole('link', { name: 'Start free' })).toHaveAttribute('href', 'https://app.example.com/signup');
    expect(screen.getByRole('link', { name: 'See pricing' })).toHaveAttribute('href', '#pricing');
  });

  it('says that conversion tracking is part of the paid plans', () => {
    render(<Hero />);
    expect(screen.getByText(/conversion tracking is included in pro and agency/i)).toBeInTheDocument();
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

  it('lets visitors re-sort links by clicks and inspect a selected link', () => {
    render(<Hero />);
    const report = within(screen.getByRole('figure'));

    const getOrder = () =>
      report.getAllByRole('listitem').map((item) => item.textContent);

    expect(getOrder()[0]).toContain('/newsletter');

    fireEvent.click(report.getByRole('button', { name: 'Sort by clicks' }));
    expect(getOrder()[0]).toContain('/instagram');

    fireEvent.click(report.getByRole('button', { name: /\/instagram/i }));
    expect(report.getByText('€0.09')).toBeInTheDocument();
  });

  it.each(['Sort by revenue', 'Sort by clicks'])('compares clicks and revenue for every link with "%s"', (order) => {
    render(<Hero />);
    fireEvent.click(screen.getByRole('button', { name: order }));
    const rows = screen.getAllByRole('listitem').filter((item) => item.classList.contains('ledger-row'));
    expect(rows).toHaveLength(3);
    rows.forEach((row) => {
      expect(row.querySelector('.ledger-fill.is-clicks')).not.toBeNull();
      expect(row.querySelector('.ledger-fill.is-revenue')).not.toBeNull();
    });
    const mostClicked = rows.find((row) => row.textContent?.includes('/instagram'));
    expect(mostClicked).toHaveTextContent('4,910');
    expect(mostClicked).toHaveTextContent('€441');
  });

  it('names the colour of clicks and of revenue', () => {
    const { container } = render(<Hero />);
    const keys = [...container.querySelectorAll('.ledger-legend > span')];
    expect(keys.map((key) => key.textContent)).toEqual(['Clicks', 'Revenue']);
    expect(keys[0].querySelector('.ledger-key')).toHaveClass('is-clicks');
    expect(keys[1].querySelector('.ledger-key')).toHaveClass('is-revenue');
  });

  it('hides decorative marks from screen readers', () => {
    const { container } = render(<Hero />);
    const marks = container.querySelectorAll('.duet-mark, .ledger-key');
    expect(marks).toHaveLength(4);
    marks.forEach((mark) => expect(mark).toHaveAttribute('aria-hidden', 'true'));
  });
});
