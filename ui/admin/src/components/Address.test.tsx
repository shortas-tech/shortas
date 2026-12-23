import { render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import Address, { AddressLink } from './Address';

/** The parts between the places where the address may wrap. */
const parts = (address: string) => {
  const { container } = render(<Address>{address}</Address>);
  const element = container.firstElementChild!;
  expect(element.textContent).toBe(address);
  return element.innerHTML.replace(/&amp;/g, '&').split('<wbr>');
};

it.each([
  ['https://go.acme.com/spring-sale', ['https://', 'go.', 'acme.', 'com/', 'spring-', 'sale']],
  ['https://a.example/?q=1&n=2', ['https://', 'a.', 'example/', '?q=', '1&n=', '2']],
  ['routes', ['routes']],
  ['a--b/', ['a--', 'b/']],
  ['/lead', ['/', 'lead']],
  ['', ['']],
])('lets %s wrap only after a slash, dot, hyphen or equals sign', (address, expected) => {
  expect(parts(address)).toEqual(expected);
});

it('is never a link by itself', () => {
  render(<Address>https://shop.example/a</Address>);
  expect(screen.queryByRole('link')).not.toBeInTheDocument();
});

it('has its unbroken address as the name of a link', () => {
  render(
    <MemoryRouter>
      <AddressLink to="/domains/d1">go.acme.com</AddressLink>
    </MemoryRouter>
  );
  expect(screen.getByRole('link', { name: 'go.acme.com' })).toHaveAttribute('href', '/domains/d1');
});
