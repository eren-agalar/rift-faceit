// The official button starts a new FACEIT sign-in flow with its own state.
// Never synthesize the accounts URL or inspect credentials, cookies or storage.
(() => {
  const home = () => self === top && location.href === 'https://www.faceit.com/tr';
  if (!home()) return false;

  const login = () => Array.from(document.querySelectorAll('button')).find(b => {
    const label = b.textContent.trim().replace(/\s+/g, ' ').toLowerCase().replace(/i\u0307/g, 'i');
    return ['giriş yap', 'log in', 'login', 'sign in'].includes(label)
      && !b.disabled && !b.closest('form,dialog,[role="dialog"],[aria-hidden="true"]')
      && b.getClientRects().length && b.getBoundingClientRect().top < 120;
  });
  // A loading shell can appear before the site's event handlers are ready.
  // Stop on a navigation or any user interaction. Never retry a click.
  const start = performance.now();
  const stop = new AbortController();
  const cancel = () => stop.abort();
  const options = { once: true, capture: true, signal: stop.signal };
  for (const type of ['pointerdown', 'keydown', 'pagehide', 'popstate'])
    window.addEventListener(type, cancel, options);
  const delays = [160, 200, 400, 800, 1600, 2400];
  const attempt = () => {
    if (stop.signal.aborted || !home() || performance.now() - start > 8000) return cancel();
    const button = login();
    if (button) {
      cancel();
      button.click();
    } else if (delays.length) {
      setTimeout(attempt, delays.shift());
    } else cancel();
  };
  setTimeout(attempt, delays.shift());
  return !!login();
})()
