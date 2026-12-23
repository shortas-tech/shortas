import { fireEvent, render, screen } from '@testing-library/react';
import Features from './Features';
import { mockNarrow } from '../testUtils';

const NAMES = [
  'Conditional routing',
  'Custom domains with automatic certificates',
  'QR code designer',
  'Click analytics and live clickstream',
  'Link checks',
  'Social previews and redirect codes',
];

describe('Features', () => {
  it('is anchored at #features for the header nav link to target', () => {
    render(<Features />);
    expect(screen.getByRole('region', { name: /everything inside your link dashboard/i })).toHaveAttribute('id', 'features');
  });

  it('presents each feature once, with every description visible on wide screens', () => {
    render(<Features />);
    expect(screen.getAllByRole('heading', { level: 3 }).map((h) => h.textContent)).toEqual(
      NAMES.map((name, index) => `0${index + 1}${name}`)
    );
    document.querySelectorAll('.feature-body').forEach((body) => expect(body).toBeVisible());
    expect(screen.queryByRole('button', { name: 'Link checks' })).toBeNull();
  });

  it('says what link checks do without naming a provider or promising to beat the first click', () => {
    const { container } = render(<Features />);
    expect(container).toHaveTextContent(/a link is blocked when one is found/i);
    expect(container).not.toHaveTextContent(/google|before visitors/i);
  });

  it('simulates conditional routing rules interactively', () => {
    render(<Features />);
    expect(screen.getByText('https://apps.apple.com/app/yourbrand')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Desktop · DE' }));
    expect(screen.getByText('https://shop.yourbrand.com/de')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'A/B test (20%)' }));
    expect(screen.getByText('https://yourbrand.com/pricing-b')).toBeInTheDocument();
  });

  it('updates the QR code style and center logo', () => {
    render(<Features />);
    expect(screen.getByText('ECC H · SVG')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Dots' }));
    expect(screen.getByLabelText('QR preview in dots style')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Center logo: On' }));
    expect(screen.getByText('ECC M · SVG')).toBeInTheDocument();
  });

  it('marks both examples as examples', () => {
    render(<Features />);
    screen.getAllByRole('figure').forEach((figure) => expect(figure).toHaveTextContent('Example'));
  });

  it('opens and closes descriptions on phones, with the first one open', () => {
    const media = mockNarrow(true);
    const { unmount } = render(<Features />);
    const button = (name: string) => screen.getByRole('button', { name });
    expect(button(NAMES[0])).toHaveAttribute('aria-expanded', 'true');
    NAMES.slice(1).forEach((name) => expect(button(name)).toHaveAttribute('aria-expanded', 'false'));

    const text = screen.getByText(/checked for known threats/i);
    expect(text).not.toBeVisible();
    fireEvent.click(button('Link checks'));
    expect(button('Link checks')).toHaveAttribute('aria-expanded', 'true');
    expect(text).toBeVisible();
    expect(button(NAMES[0])).toHaveAttribute('aria-expanded', 'true');

    fireEvent.click(button('Link checks'));
    expect(text).not.toBeVisible();
    unmount();
    media.restore();
  });
});
