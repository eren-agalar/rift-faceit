// Only the top-level FACEIT page. No privileged IPC, storage, or changes to account data.
(() => {
  if (self !== top || location.origin !== 'https://www.faceit.com') return;

  const landing = () => /^\/(?:en|tr|de|fr|es|ru)\/?$/.test(location.pathname);
  if (landing() && !navigator.connection?.saveData) {
    const hint = () => {
      if (!document.head || document.querySelector('link[rel="preconnect"][href*="cdn-frontend.faceit-cdn.net"]')) return;
      const link=document.createElement('link');
      link.rel='preconnect';
      link.href='https://cdn-frontend.faceit-cdn.net';
      document.head.appendChild(link);
    };
    if (document.head) hint();
    else {
      const inject=new MutationObserver(()=>{if(document.head){inject.disconnect();hint();}});
      inject.observe(document,{childList:true,subtree:true});
      addEventListener('DOMContentLoaded',()=>inject.disconnect(),{once:true});
    }
  }
  let low = false;
  const paused = new WeakSet();
  function updateVideo(v, loading = false) {
    if (!(v instanceof HTMLVideoElement)) return;
    const resting = document.hidden || low;
    if (resting && (!v.paused || (loading && v.readyState === 0)) && v.autoplay && v.muted && !v.controls && !v.srcObject &&
        !v.ended && !document.fullscreenElement && document.pictureInPictureElement !== v &&
        /^\/(?:en|tr|de|fr|es|ru)(?:\/cs2)?\/?$/.test(location.pathname)) {
      paused.add(v);
      v.pause();
    } else if (!resting && paused.delete(v) && v.paused && !v.ended && v.muted && v.autoplay && !v.controls) {
      v.play().catch(() => {});
    }
  }
  const sync = () => document.querySelectorAll('video').forEach(v => updateVideo(v));
  // Pause before decoding a stream of background frames. Keep 'playing' as a fallback.
  document.addEventListener('loadstart', e => updateVideo(e.target, true), true);
  document.addEventListener('play', e => updateVideo(e.target), true);
  document.addEventListener('playing', e => updateVideo(e.target), true);
  document.addEventListener('visibilitychange', sync);

  // Only background, looped CSS transforms used for the public homepage's rotating titles.
  // The site controls all match pages, notifications and finite UI transitions.
  const held = new Set();
  const interactive = 'a,button,input,select,textarea,dialog,[role="alert"],[role="button"],[role="dialog"],[role="status"],[aria-live],[contenteditable]';
  function restAnimation(a) {
    const e = a.effect, t = e?.target;
    if (!(a instanceof CSSAnimation) || a.playState !== 'running' || t?.tagName !== 'DIV' ||
        t.childElementCount < 4 || t.childElementCount > 12 || t.closest(interactive) || t.querySelector(interactive)) return;
    const words = [...t.children].map(n=>n.textContent.trim());
    if (words[0] !== words[words.length-1] || words.some(w => !w || w.length>24)) return;
    const spec = e.getTiming();
    if (spec.iterations !== Infinity || !(spec.duration >= 5000) || !e.getKeyframes().some(k=>'transform' in k)) return;
    a.pause();
    held.add(a);
  }
  function syncMotion() {
    for (const a of held) if (!a.effect?.target?.isConnected || a.playState==='idle') held.delete(a);
    if (low && landing() && !document.hidden) {
      for (const a of document.getAnimations()) restAnimation(a);
    } else {
      for (const a of held) if (a.effect?.target?.isConnected && a.playState === 'paused') a.play();
      held.clear();
    }
  }
  addEventListener('rift-budget', event => {
    const next = !!event.detail;
    if(low===next)return;
    low=next;
    sync();
    // On initial navigation, animationstart handles new animations without an early layout pass.
    if(!low || document.readyState==='complete') syncMotion();
  });
  document.addEventListener('visibilitychange', syncMotion);
  document.addEventListener('animationstart', e => {
    if (low && landing() && !document.hidden && e.target?.tagName === 'DIV')
      for (const a of e.target.getAnimations()) restAnimation(a);
  },true);
  document.addEventListener('animationcancel', e => {
    if (held.size) for (const a of held) if (a.effect?.target === e.target || !a.effect?.target?.isConnected) held.delete(a);
  },true);
})();