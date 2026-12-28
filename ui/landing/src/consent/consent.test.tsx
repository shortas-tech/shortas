import { act, fireEvent, render, screen, within } from '@testing-library/react';
import App from '../App';
import { track } from './analytics';
import { initConsent, STORAGE_KEY } from './consent';

vi.mock('virtual:legal-pages', () => ({ default: [] }));

const ID = 'G-TEST000000';
const DAY = 24 * 60 * 60 * 1000;
let stop = () => {};

const start = (id = ID) => {
  window.__APP_ENV__ = { REACT_APP_GA_MEASUREMENT_ID: id };
  stop();
  stop = initConsent();
};
const open = (id?: string) => { start(id); return render(<App />); };
const stored = () => JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null');
const store = (analytics: boolean, daysAgo: number, change = {}) =>
  localStorage.setItem(STORAGE_KEY, JSON.stringify({ version: 1, analytics, at: Date.now() - daysAgo * DAY, ...change }));
const banner = () => screen.queryByRole('complementary', { name: 'May we count your visit?' });
const press = (name: string) => fireEvent.click(screen.getByRole('button', { name }));
const scripts = () => [...document.querySelectorAll('script')].map((s) => s.src);
const commands = () => ((window.dataLayer ?? []) as IArguments[]).map((command) => [...command]);
const sent = (kind: string) => commands().filter(([name]) => name === kind);

beforeEach(() => {
  // Links are only counted here, not followed.
  document.addEventListener('click', noNavigation);
});
const noNavigation = (event: Event) => { if ((event.target as Element).closest('a')) event.preventDefault(); };

afterEach(() => {
  document.removeEventListener('click', noNavigation);
  vi.restoreAllMocks();
  vi.useRealTimers();
  localStorage.clear();
  start(''); // stops measuring
  document.querySelectorAll('script').forEach((script) => script.remove());
  delete window.dataLayer;
  delete window.__APP_ENV__;
  delete window[`ga-disable-${ID}`];
  window.history.replaceState(null, '', '/');
});

describe('before a choice', () => {
  it('shows the banner, and neither stores nor loads anything', () => {
    open();
    expect(banner()).toBeInTheDocument();
    fireEvent.scroll(window);
    fireEvent.click(screen.getAllByRole('link', { name: 'Start free' })[0]);
    expect(stored()).toBeNull();
    expect(scripts()).toEqual([]);
    expect(window.dataLayer).toBeUndefined();
  });

  it('comes before the rest of the page, and says who gets the data', () => {
    const { container } = open();
    expect(container.querySelector('a, button')).toHaveAttribute('href', '/cookies/');
    expect(banner()).toHaveTextContent('Google receives this data');
  });

  it('offers both answers alike, and no way to close it without one', () => {
    open();
    const buttons = within(banner()!).getAllByRole('button');
    expect(buttons.map((b) => b.textContent)).toEqual(['Reject', 'Accept']);
    expect(buttons[0].className).toBe(buttons[1].className);
  });
});

describe('without a measurement ID', () => {
  it.each(['', 'G-XXXXXXXXXX', 'UA-123', 'G-1"><script>'])('"%s" gives no banner, settings or script', (id) => {
    store(true, 1);
    window.history.replaceState(null, '', '/#cookie-settings');
    open(id);
    expect(banner()).toBeNull();
    expect(screen.queryByRole('button', { name: 'Cookie settings' })).toBeNull();
    expect(scripts()).toEqual([]);
  });
});

describe('the choice', () => {
  it('rejecting takes one click and loads nothing', () => {
    open();
    press('Reject');
    expect(banner()).toBeNull();
    expect(stored()).toMatchObject({ version: 1, analytics: false });
    expect(scripts()).toEqual([]);
    expect(sent('config')).toEqual([]);
  });

  it('accepting takes one click and starts measuring without advertising', () => {
    open();
    press('Accept');
    expect(banner()).toBeNull();
    expect(stored()).toMatchObject({ version: 1, analytics: true });
    expect(scripts()).toEqual([`https://www.googletagmanager.com/gtag/js?id=${ID}`]);
    expect(commands().map(([name]) => name)).toEqual(['consent', 'js', 'config']);
    expect(sent('consent')[0]).toEqual(['consent', 'default', {
      ad_storage: 'denied', ad_user_data: 'denied', ad_personalization: 'denied', analytics_storage: 'granted',
    }]);
    const [, id, settings] = sent('config')[0] as [string, string, Record<string, unknown>];
    expect(id).toBe(ID);
    expect(settings).toMatchObject({
      cookie_domain: 'none', cookie_update: false, allow_google_signals: false, allow_ad_personalization_signals: false,
    });
    expect(settings.cookie_expires).toBeGreaterThan(180 * 24 * 60 * 60);
    expect(settings.cookie_expires).toBeLessThanOrEqual(184 * 24 * 60 * 60);
  });

  it.each([true, false])('is remembered a month later (accepted: %s)', (analytics) => {
    store(analytics, 30);
    open();
    expect(banner()).toBeNull();
    expect(scripts()).toHaveLength(analytics ? 1 : 0);
  });

  it('cookies set on a later visit end with the choice', () => {
    store(true, 150);
    open();
    expect((sent('config')[0][2] as { cookie_expires: number }).cookie_expires).toBeLessThanOrEqual(35 * 24 * 60 * 60);
  });

  it.each([
    ['7 months old', () => store(true, 214)],
    ['about an earlier purpose', () => store(true, 1, { version: 0 })],
    ['from the future', () => store(true, -2)],
    ['incomplete', () => store(true, 1, { at: undefined })],
    ['unreadable', () => localStorage.setItem(STORAGE_KEY, '{')],
  ])('is asked for again when it is %s', (_, prepare) => {
    prepare();
    document.cookie = '_ga=left-over';
    open();
    expect(banner()).toBeInTheDocument();
    expect(scripts()).toEqual([]);
    expect(document.cookie).toBe('');
  });

  it('counts until the visitor leaves when nothing can be stored', () => {
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => { throw new Error('blocked'); });
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new Error('blocked'); });
    open();
    press('Accept');
    expect(banner()).toBeNull();
    expect(scripts()).toHaveLength(1);
  });

  it('follows a change in another tab', () => {
    store(true, 1);
    open();
    store(false, 0);
    act(() => { window.dispatchEvent(new StorageEvent('storage', { key: STORAGE_KEY })); });
    expect(window[`ga-disable-${ID}`]).toBe(true);
  });
});

describe('cookie settings', () => {
  it('show the current choice, and closing keeps it', () => {
    store(false, 30);
    open();
    const before = stored();
    const opener = screen.getByRole('button', { name: 'Cookie settings' });
    opener.focus();
    press('Cookie settings');
    expect(banner()).toHaveTextContent('Your choice now: rejected.');
    expect(banner()).toHaveFocus();
    press('Close cookie settings');
    expect(banner()).toBeNull();
    expect(stored()).toEqual(before);
    expect(opener).toHaveFocus();
  });

  it('open from the address in the cookie policy, once', () => {
    store(true, 1);
    window.history.replaceState(null, '', '/?utm_source=x#cookie-settings');
    open();
    expect(banner()).toHaveTextContent('Your choice now: accepted.');
    press('Close cookie settings');
    expect(window.location.href).toMatch(/\/\?utm_source=x$/);
  });

  it('withdrawing stops measuring at once and deletes only the cookies of analytics', () => {
    store(true, 1);
    open();
    for (const cookie of ['_ga=1', '_ga_TEST000000=2', '_gather=3']) document.cookie = cookie;
    press('Cookie settings');
    press('Reject');
    expect(window[`ga-disable-${ID}`]).toBe(true);
    expect(document.cookie).toBe('_gather=3');
    document.cookie = '_gather=; Max-Age=0';
    expect(sent('consent').at(-1)).toEqual(['consent', 'update', expect.objectContaining({ analytics_storage: 'denied' })]);
    fireEvent.click(screen.getAllByRole('link', { name: 'Start free' })[0]);
    expect(sent('event')).toEqual([]);
  });

  it('cookies set by a script that finished loading after the rejection are deleted', () => {
    open();
    press('Accept');
    press('Cookie settings');
    press('Reject');
    document.cookie = '_ga=late';
    document.querySelector('script')!.dispatchEvent(new Event('load'));
    expect(document.cookie).toBe('');
  });

  it('accepting again measures without a reload or a second script', () => {
    open();
    press('Accept');
    press('Cookie settings');
    press('Reject');
    press('Cookie settings');
    press('Accept');
    expect(window[`ga-disable-${ID}`]).toBe(false);
    expect(scripts()).toHaveLength(1);
    expect(sent('consent').at(-1)).toEqual(['consent', 'update', expect.objectContaining({ analytics_storage: 'granted', ad_storage: 'denied' })]);
    expect(sent('config')).toHaveLength(2);
  });
});

describe('events', () => {
  it('count each button that leads to signing up or a plan', () => {
    store(true, 1);
    const { container } = open();
    const press = (selector: string) => fireEvent.click(container.querySelector(selector)!);
    press('.header-cta');
    press('.hero-actions .btn-brand');
    press('.ai-actions .btn-brand');
    press('.closing-actions .btn-brand');
    const pricing = within(container.querySelector<HTMLElement>('#pricing')!);
    for (const link of pricing.getAllByRole('link')) fireEvent.click(link);
    expect(sent('event').map(([, name, params]) => [name, ...Object.values(params as object)])).toEqual([
      ['start_free', 'header'],
      ['start_free', 'hero'],
      ['start_free', 'ai_assistants'],
      ['start_free', 'closing'],
      ['select_plan', 'free'],
      ['select_plan', 'pro'],
      ['select_plan', 'agency'],
    ]);
  });

  it('are not kept for later without consent', () => {
    start();
    track('select_plan', { plan: 'pro' });
    expect(window.dataLayer).toBeUndefined();
  });
});
