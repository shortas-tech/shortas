import { act, fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import Layout from './Layout';

jest.mock('../config/auth', () => ({
  currentUser: () => ({ id: 'admin-1', name: 'Alice', email: 'alice@shortas.com' }),
  signOut: jest.fn(),
}));

let resize: (phone: boolean) => void;

const show = (phone: boolean) => {
  let listener: () => void = () => undefined;
  const query = {
    matches: phone,
    addEventListener: (_: string, f: () => void) => (listener = f),
    removeEventListener: () => undefined,
  };
  window.matchMedia = (() => query) as unknown as typeof window.matchMedia;
  resize = (matches) => {
    query.matches = matches;
    act(() => listener());
  };
  render(
    <MemoryRouter>
      <Layout>
        <h1>Page</h1>
      </Layout>
    </MemoryRouter>
  );
};

afterEach(() => {
  delete (window as Partial<Window>).matchMedia;
});

const drawer = () => document.getElementById('navigation') as HTMLElement;
const menu = () => screen.getByRole('button', { name: 'Open menu' });
const openDrawer = () => {
  menu().focus();
  fireEvent.click(menu());
  expect(drawer()).not.toHaveAttribute('inert');
};
const expectClosed = () => {
  expect(drawer()).toHaveAttribute('inert');
  expect(menu()).toHaveAttribute('aria-expanded', 'false');
  expect(menu()).toHaveFocus();
};

it('is announced as Shortas Admin', () => {
  show(false);
  const logo = screen.getByRole('link', { name: 'Shortas Admin' });
  expect(logo).toHaveAttribute('href', '/');
  expect(logo).toHaveTextContent('shortas.Admin');
  expect(drawer()).not.toHaveAttribute('inert');
});

it('shows the logo in the top bar on a phone, with the drawer out of reach', () => {
  show(true);
  const topbar = menu().parentElement as HTMLElement;
  expect(topbar).toHaveTextContent('shortas.Admin');
  expect(drawer()).toHaveAttribute('inert');
});

it('opens the drawer with the focus inside and the page out of reach', () => {
  show(true);
  openDrawer();
  expect(screen.getByRole('button', { name: 'Close menu' })).toHaveFocus();
  expect(menu()).toHaveAttribute('aria-expanded', 'true');
  expect(screen.getByRole('main').parentElement).toHaveAttribute('inert');
});

it.each([
  ['Escape', () => fireEvent.keyDown(document.activeElement!, { key: 'Escape' })],
  ['the backdrop', () => fireEvent.click(screen.getByTestId('backdrop'))],
  ['choosing a page', () => fireEvent.click(screen.getByRole('link', { name: 'Users' }))],
  ['its button', () => fireEvent.click(screen.getByRole('button', { name: 'Close menu' }))],
])('closes with %s and gives the focus back', (_, close) => {
  show(true);
  openDrawer();
  close();
  expectClosed();
  expect(document.body.style.overflow).toBe('');
});

it('leaves the page reachable when the window grows with the drawer open', () => {
  show(true);
  openDrawer();
  resize(false);
  expect(drawer()).not.toHaveAttribute('inert');
  expect(screen.getByRole('main').parentElement).not.toHaveAttribute('inert');
  resize(true);
  expect(drawer()).toHaveAttribute('inert');
});
