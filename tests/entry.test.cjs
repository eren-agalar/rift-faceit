// No network, profiles, cookies or FACEIT credentials.
const assert = require('node:assert/strict');
const { test } = require('node:test');
const vm = require('node:vm');
const fs = require('node:fs');
const code = fs.readFileSync(require.resolve('../src/entry.js'), 'utf8');
const home = 'https://www.faceit.com/tr';

function open({ href = home, frame = false, label = 'GİRİŞ YAP', delay = 0, form = false, hidden = false } = {}) {
  let now = 0, clicks = 0;
  const tasks = [];
  const win = new EventTarget();
  const button = {
    textContent: label, closest: () => form, getClientRects: () => hidden ? [] : [{}],
    getBoundingClientRect: () => ({top: 15}), click: () => ++clicks
  };
  const ctx = {
    location: { href }, window: win, self: win, top: frame ? {} : win, AbortController,
    performance: { now: () => now },
    document: { querySelectorAll: () => now >= delay ? [button] : [] },
    setTimeout: (fn, ms) => tasks.push(() => { now += ms; fn(); })
  };
  const waiting = vm.runInNewContext(code, ctx);
  const run = () => {
    while (tasks.length) {
      assert.ok(now < 10000);
      tasks.shift()();
    }
    return clicks;
  };
  return {waiting, ctx, run};
}
test('guest button, including delayed rendering, is used exactly once', () => {
  for (const label of ['GİRİŞ YAP','Giriş yap','Log in','LOGIN','Sign in']) {
    const guest = open({ label });
    assert.equal(guest.waiting, true);
    assert.equal(guest.run(), 1);
  }
  assert.equal(open({delay: 700}).run(), 1);
});
test('each supported FACEIT locale opens its own sign-in flow', () => {
  for (const [id, label] of Object.entries({en:'LOG IN', tr:'GİRİŞ YAP', de:'ANMELDEN', fr:'SE CONNECTER', es:'INICIAR SESIÓN', ru:'ВОЙТИ'})) {
    const href = 'https://www.faceit.com/' + id;
    assert.equal(open({ href, label }).run(), 1);
    assert.equal(open({ href, label:'Profile' }).run(), 0);
    assert.equal(open({ href: href + '/cs2', label }).run(), 0);
  }
});
test('signed-in home remains on home without a login action', () => {
  const session = open({label:'Profile'});
  assert.equal(session.waiting, false);
  assert.equal(session.run(), 0);
  assert.equal(session.ctx.location.href, home);
});
test('other origins, callback, game and account pages are never clicked', () => {
  for (const href of ['https://www.faceit.com.example.org/tr', home + '?code=demo',
    home + '/cs2', 'https://accounts.faceit.com/login', 'http://www.faceit.com/tr']) {
    assert.equal(open({href}).run(), 0);
  }
  for(const option of [{frame:true}, {form:true}, {hidden:true}]) assert.equal(open(option).run(),0);
});
test('cancel on user input, navigation or late buttons', () => {
  for (const type of ['pointerdown','keydown','popstate','pagehide']) {
    const session = open();
    session.ctx.window.dispatchEvent(new Event(type));
    assert.equal(session.run(), 0);
  }
  const changed = open();
  changed.ctx.location.href = home + '/cs2';
  assert.equal(changed.run(), 0);
  assert.equal(open({delay: 9000}).run(), 0);
});
