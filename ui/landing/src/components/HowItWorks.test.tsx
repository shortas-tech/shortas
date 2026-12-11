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

  it('marks conversions as part of Pro', () => {
    const { container } = render(<HowItWorks />);
    expect(container).toHaveTextContent(/with pro, follow them through to conversions/i);
  });

  it('does not render a connector after the last step', () => {
    const { container } = render(<HowItWorks />);
    const steps = container.querySelectorAll('.step');
    expect(steps).toHaveLength(3);

    const connectors = container.querySelectorAll('.step-connector');
    expect(connectors).toHaveLength(2);
    expect(steps[2].querySelector('.step-connector')).toBeNull();
  });
});
