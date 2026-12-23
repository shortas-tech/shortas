/** Whether a menu, select or the notifications are open. Escape then closes that, not the view under it. */
export const isMenuOpen = (): boolean =>
  document.querySelector('[aria-haspopup][aria-expanded="true"], .nb-button[aria-expanded="true"]') !== null;
