// The page around the keyboard: themes, demonstrations, features and the latest release.
'use strict';

const $all = s => [...document.querySelectorAll(s)];
const root = document.documentElement.style;

// ---- colours -------------------------------------------------------------

const rgb = css => {
  const n = css.startsWith('#') ? [1, 3, 5].map(i => parseInt(css.slice(i, i + 2), 16)) : css.match(/[\d.]+/g).map(Number);
  return { r: n[0], g: n[1], b: n[2], a: n[3] ?? 1 };
};
const mix = (a, b, t) => ({ r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: 1 });
const css = c => `rgb(${Math.round(c.r)} ${Math.round(c.g)} ${Math.round(c.b)})`;
const isDark = c => c.r * 0.3 + c.g * 0.59 + c.b * 0.11 < 128;

/// The whole page wears the theme of the keyboard.
function wear(t) {
  const letter = rgb(t.letter), dark = !isDark(letter);
  // Behind glass there is whatever is there; the page has nothing but a colour.
  const bg = rgb(t.bg), solid = mix(dark ? rgb('#0a0c14') : rgb('#ffffff'), bg, Math.max(bg.a, 0.55));
  const page = mix(solid, dark ? rgb('#000000') : rgb('#ffffff'), dark ? 0.24 : 0.42);
  const vars = {
    page: css(page), surface: css(mix(page, letter, dark ? 0.05 : 0.045)), raised: css(mix(page, letter, dark ? 0.12 : 0.1)),
    line: css(mix(page, letter, 0.17)), letter: t.letter, legend: t.legend, accent: t.accent, 'accent-text': t.accentText,
    bg: t.bg, key: t.key, special: t.special, rim: t.rim, shadow: t.shadow, enter: t.enter, 'on-accent': t.onAccent,
    active: t.active, 'on-active': t.onActive, down: t.down, 'on-down': t.onDown, locked: t.locked, glow: t.textShadow,
  };
  for (const [name, value] of Object.entries(vars)) root.setProperty('--' + name, value);
  root.colorScheme = dark ? 'dark' : 'light';
  document.querySelector('meta[name=theme-color]').content = vars.page;
}

// ---- pickers -------------------------------------------------------------

/// A group where the arrow keys move the choice, as in any radio group.
function radios(box, names, fill, pick) {
  const all = names.map(name => {
    const b = document.createElement('button');
    b.type = 'button';
    b.setAttribute('role', 'radio');
    b.dataset.name = name;
    fill(b, name);
    b.addEventListener('click', () => pick(name));
    box.append(b);
    return b;
  });
  box.addEventListener('keydown', e => {
    const by = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!by) return;
    e.preventDefault();
    const next = all[(all.indexOf(document.activeElement) + by + all.length) % all.length];
    next.focus();
    pick(next.dataset.name);
  });
  return chosen => all.forEach(b => {
    const on = b.dataset.name === chosen;
    b.setAttribute('aria-checked', on);
    b.tabIndex = on ? 0 : -1;
  });
}

const MODES = { full: 'Full', split: 'Split', mini: 'Mini' };
const markMode = radios(document.getElementById('modes'), Object.keys(MODES), (b, m) => { b.textContent = MODES[m]; }, m => { Bramble.stop(); Bramble.setMode(m); });

const themeOf = name => BRAMBLE.themes.find(t => t.name === name);
const markTheme = radios(document.getElementById('themes'), BRAMBLE.themes.map(t => t.name), (b, name) => {
  const t = themeOf(name), sample = document.createElement('i');
  b.className = 'theme';
  // Squares stand for "see-through", as they do in the app.
  const behind = { frosted: ', linear-gradient(120deg, #1c4e9e, #6a4bb8 55%, #c65b7c)', clear: ', repeating-conic-gradient(#6c7077 0 25%, #53565c 0 50%) 0 0 / 14px 14px' }[t.style] ?? '';
  sample.style.background = `linear-gradient(${t.bg}, ${t.bg})${behind}`;
  for (const color of [t.key, t.key, t.special, t.accent]) {
    const key = document.createElement('b');
    key.style.background = color;
    sample.append(key);
  }
  b.append(sample, name);
}, name => Bramble.setTheme(name));

const store = {
  get: () => { try { return localStorage.getItem('theme'); } catch { return null; } },
  set: name => { try { localStorage.setItem('theme', name); } catch { /* private window */ } },
};
Bramble.onChange((state, theme) => {
  markMode(state.mode);
  if (theme && theme.name !== root.getPropertyValue('--name')) {
    root.setProperty('--name', theme.name);
    wear(theme);
    markTheme(theme.name);
    store.set(theme.name);
  }
});

// ---- demonstrations ------------------------------------------------------

const say = document.getElementById('say');
for (const [name, scene] of Object.entries(Bramble.SCENES)) {
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'chip';
  b.dataset.scene = name;
  b.textContent = scene.title;
  document.getElementById('scenes').append(b);
}
Bramble.onScene((name, done) => {
  $all('.chip').forEach(b => b.setAttribute('aria-pressed', b.dataset.scene === name));
  if (name) say.textContent = Bramble.SCENES[name].say;
});
let asked = false;
$all('[data-scene]').forEach(b => b.addEventListener('click', () => {
  asked = true;
  document.getElementById('try').scrollIntoView({ block: 'start', behavior: Bramble.calm.matches ? 'auto' : 'smooth' });
  Bramble.play(b.dataset.scene);
}));

const wanted = themeOf(store.get()) ?? themeOf(matchMedia('(prefers-color-scheme: light)').matches ? 'Light' : 'Modern');
Bramble.start(wanted.name);
document.getElementById('screen').addEventListener('pointerdown', () => { asked = true; }, true);
document.getElementById('screen').addEventListener('keydown', () => { asked = true; }, true);
// It shows itself once, unless someone is already trying it or prefers a still page.
new IntersectionObserver((seen, watcher) => {
  if (!seen.some(s => s.isIntersecting)) return;
  watcher.disconnect();
  setTimeout(() => { if (!asked && !Bramble.calm.matches) Bramble.play('typo'); }, 1100);
}, { threshold: 0.55 }).observe(document.getElementById('screen'));

// ---- features ------------------------------------------------------------

const stage = document.getElementById('stage');
const articles = $all('#walk article').map(a => {
  const [w, h] = a.dataset.size.split('x'), own = a.querySelector('img');
  Object.assign(own, { width: w, height: h, loading: 'lazy' });
  own.src = a.dataset.image;
  const large = Object.assign(new Image(w, h), { loading: 'lazy', alt: '', src: a.dataset.image });
  stage.append(large);
  return { a, large };
});
const lit = chosen => articles.forEach(({ a, large }) => {
  a.classList.toggle('on', a === chosen);
  large.classList.toggle('on', a === chosen);
});
lit(articles[0].a);
const reader = new IntersectionObserver(seen => {
  const s = seen.find(s => s.isIntersecting);
  if (s) lit(s.target);
}, { rootMargin: '-49% 0px -49% 0px' });
articles.forEach(({ a }) => reader.observe(a));

// ---- the latest release --------------------------------------------------

const put = (name, text) => $all(`[data-release=${name}]`).forEach(e => { e.textContent = text; });
async function release() {
  const r = await fetch('https://api.github.com/repos/Kintoyyy/bramble/releases/latest');
  if (!r.ok) return; // The page says enough without it.
  const { tag_name: tag, published_at: day, assets } = await r.json();
  const file = assets.find(a => a.name.endsWith('.exe'));
  if (!file) return;
  const size = `${Math.round(file.size / 1024)} KB`, version = tag.replace(/^v/, '');
  put('line', `Version ${version}, ${size}. Free and open source, for Windows 11 on ARM64.`);
  put('size', size);
  put('version', version);
  put('date', new Date(day).toLocaleDateString('en', { year: 'numeric', month: 'long', day: 'numeric' }));
  put('hash', file.digest?.replace('sha256:', '') ?? '');
  $all('[data-live]').forEach(e => { e.hidden = !e.querySelector('dd').textContent; });
}
release().catch(() => {});

// ---- will it run here? ---------------------------------------------------

async function device() {
  const note = document.getElementById('device'), agent = navigator.userAgentData;
  let text = '';
  if (!/Windows/.test(navigator.userAgent)) text = 'You are not on Windows right now. Open this page on your tablet to install Bramble.';
  else if (agent?.getHighEntropyValues) {
    const { architecture } = await agent.getHighEntropyValues(['architecture']);
    if (architecture === 'arm') text = 'This device has an ARM processor, so Bramble runs on it.';
    if (architecture === 'x86') text = 'This device has an Intel or AMD processor. Bramble only runs on ARM64 so far.';
  }
  note.textContent = text;
  note.hidden = !text;
}
device().catch(() => {});
