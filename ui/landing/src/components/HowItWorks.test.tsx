import { render, screen } from '@testing-library/react';
import HowItWorks from './HowItWorks';

describe('HowItWorks', () => {
  it('renders the three steps of the hosted service in order', () => {
    render(<HowItWorks />);
    const titles = screen.getAllByRole('heading', { level: 3 }).map((h) => h.textContent);
    expect(titles).toEqual(['Add your domain', 'Create a link', 'See results']);
  });

  it('asks for no deployment', () => {
    const { container } = render(<HowItWorks />);
    expect(container).not.toHaveTextContent(/deploy|docker|clone|terraform/i);
  });

  it('marks conversions as part of the paid plans', () => {
    const { container } = render(<HowItWorks />);
    expect(container).toHaveTextContent(/with pro or agency, follow them through to conversions/i);
  });
});
