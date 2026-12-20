import { fireEvent, render, screen } from '@testing-library/react';
import Features from './Features';

describe('Features', () => {
  it('is anchored at #features for the header nav link to target', () => {
    render(<Features />);
    expect(screen.getByRole('region', { name: /everything inside your link dashboard/i })).toHaveAttribute('id', 'features');
  });

  it('simulates conditional routing rules interactively', () => {
    render(<Features />);
    expect(screen.getByRole('tab', { name: /conditional routing/i })).toHaveAttribute('aria-selected', 'true');
    expect(screen.getByText('https://apps.apple.com/app/yourbrand')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Desktop · DE' }));
    expect(screen.getByText('https://shop.yourbrand.com/de')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'A/B test (20%)' }));
    expect(screen.getByText('https://yourbrand.com/pricing-b')).toBeInTheDocument();
  });

  it('switches to Click analytics and toggles between insights and metrics', () => {
    render(<Features />);
    fireEvent.click(screen.getByRole('tab', { name: /click analytics/i }));

    expect(screen.getByText('Traffic sources')).toBeInTheDocument();
    expect(screen.getByText('Instagram')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Human vs. Bot' }));
    expect(screen.getByText('Sessions')).toBeInTheDocument();
    expect(screen.getByText('94%')).toBeInTheDocument();
  });

  it('switches to QR designer and updates style, color, and center logo', () => {
    render(<Features />);
    fireEvent.click(screen.getByRole('tab', { name: /qr designer/i }));

    expect(screen.getByText('ECC H · SVG')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Dots' }));
    expect(screen.getByLabelText('QR preview in dots style')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Center logo: On' }));
    expect(screen.getByText('ECC M · SVG')).toBeInTheDocument();
  });

  it('switches to Live clickstream and supports filtering and pausing', () => {
    render(<Features />);
    fireEvent.click(screen.getByRole('tab', { name: /live clickstream/i }));

    expect(screen.getByText('/spring-sale')).toBeInTheDocument();
    expect(screen.getByText('/pricing')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Bot' }));
    expect(screen.getByText('/pricing')).toBeInTheDocument();
    expect(screen.queryByText('/spring-sale')).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /live · 5s/i }));
    expect(screen.getByRole('button', { name: 'Paused' })).toBeInTheDocument();
  });

  it('lists all six dashboard capability cards', () => {
    render(<Features />);
    [
      'Conditional routing & A/B splits',
      'Human vs. bot analytics',
      'Real-time clickstream',
      'Branded SVG QR codes',
      'Custom social previews & HTTP codes',
      'Custom domains & fallback pages',
    ].forEach((heading) => {
      expect(screen.getByRole('heading', { level: 3, name: heading })).toBeInTheDocument();
    });
  });
});
