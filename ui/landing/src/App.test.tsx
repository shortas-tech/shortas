import React from 'react';
import { render } from '@testing-library/react';
import App from './App';

test('renders the sections in buying order', () => {
  const { container } = render(<App />);
  const sections = Array.from(container.querySelectorAll('section')).map((s) => s.id || s.classList[0]);
  expect(sections).toEqual([
    'top',
    'conversions',
    'agencies',
    'features',
    'ai',
    'how-it-works',
    'pricing',
    'faq',
    'closing',
  ]);
});

test('every link to a section has a section to go to', () => {
  const { container } = render(<App />);
  const anchors = Array.from(container.querySelectorAll('a[href^="#"]')).map((a) => a.getAttribute('href') as string);
  expect(anchors.length).toBeGreaterThan(0);
  anchors.forEach((href) => expect(container.querySelector(href)).not.toBeNull());
});

test('shows no documentation link without a configured guide', () => {
  const { container } = render(<App />);
  expect(container.querySelector('a[target="_blank"]')).toBeNull();
});

test('offers only the hosted service', () => {
  const { container } = render(<App />);
  expect(container).not.toHaveTextContent(/open.source|self-host|github|source code|MIT license/i);
  expect(container.querySelector('a[href*="github.com"], a[href*="/deployment"]')).toBeNull();
});

test('makes no claims the product cannot back up', () => {
  const { container } = render(<App />);
  expect(container).not.toHaveTextContent(/uptime|gdpr|compliant|trusted by|google safe browsing/i);
});
