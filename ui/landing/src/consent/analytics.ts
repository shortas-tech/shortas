/**
 * Google Analytics. Nothing here runs before the visitor accepts: see
 * `consent.ts`, which starts and stops it.
 */
declare global {
  interface Window {
    dataLayer?: unknown[];
    [disabled: `ga-disable-${string}`]: boolean | undefined;
  }
}

let running: string | null = null;

// Google's script reads the `arguments` object itself: an array is ignored.
function gtag(..._command: unknown[]) {
  (window.dataLayer ??= []).push(arguments);
}

const DENIED = { ad_storage: 'denied', ad_user_data: 'denied', ad_personalization: 'denied' };

/** Deletes the cookies of Google Analytics on this host. */
export const deleteAnalyticsCookies = () => {
  for (const cookie of document.cookie.split(';')) {
    const name = cookie.split('=')[0].trim();
    if (name === '_ga' || name.startsWith('_ga_')) document.cookie = `${name}=; Max-Age=0; Path=/`;
  }
};

/** Starts measuring. The cookies end after `seconds`, with the visitor's choice. */
export const startAnalytics = (id: string, seconds: number) => {
  if (running) return;
  running = id;
  window[`ga-disable-${id}`] = false;

  const src = `https://www.googletagmanager.com/gtag/js?id=${id}`;
  const loaded = document.querySelector(`script[src="${src}"]`) !== null;
  gtag('consent', loaded ? 'update' : 'default', { ...DENIED, analytics_storage: 'granted' });
  if (!loaded) {
    const script = document.createElement('script');
    script.async = true;
    script.src = src;
    // Rejected while it was loading.
    script.onload = () => { if (!running) deleteAnalyticsCookies(); };
    document.head.append(script);
    gtag('js', new Date());
  }
  gtag('config', id, {
    // This host only: not the dashboard, the API or short links.
    cookie_domain: 'none',
    cookie_expires: seconds,
    cookie_update: false,
    allow_google_signals: false,
    allow_ad_personalization_signals: false,
  });
};

/** Stops measuring at once. The script can't be unloaded, but sends nothing. */
export const stopAnalytics = () => {
  if (running) {
    window[`ga-disable-${running}`] = true;
    gtag('consent', 'update', { ...DENIED, analytics_storage: 'denied' });
    running = null;
  }
  deleteAnalyticsCookies();
};

interface Events {
  /** A button that leads to signing up, and where it is on the page. */
  start_free: { place: 'header' | 'hero' | 'ai_assistants' | 'closing' };
  /** A plan's button in the pricing section. */
  select_plan: { plan: 'free' | 'pro' | 'agency' };
}

/** Counts an event, if the visitor accepted. */
export const track = <Name extends keyof Events>(name: Name, params: Events[Name]) => {
  if (running) gtag('event', name, params);
};
