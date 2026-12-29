// A small copy of Bramble that runs in the browser. Keys, themes and words come from data.js,
// which the app itself writes. `Bramble` is what site.js uses.
'use strict';

const Bramble = (() => {
  const $ = id => document.getElementById(id);
  const screen = $('screen'), desk = $('desk'), board = $('board'), pointer = $('pointer'), finger = $('finger');
  board.replaceChildren(); // only a picture of it, for when this does not run
  const HOLD = 420, REPEAT = 45;
  const calm = matchMedia('(prefers-reduced-motion: reduce)');
  const wait = ms => new Promise(r => setTimeout(r, ms));
  const make = (tag, name, parent = board) => {
    const e = document.createElement(tag);
    if (name) e.className = name;
    parent.append(e);
    return e;
  };

  // ---- icons ------------------------------------------------------------

  const outline = '<rect x="3" y="5" width="18" height="14" rx="2.5"/>';
  const box = (x, y, w, h = 3) => `<rect class="f" x="${x}" y="${y}" width="${w}" height="${h}" rx="1"/>`;
  const ICONS = {
    e8ac: '<path d="M9 5H6.5a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2H9M15 5h2.5a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H15M12 3v18M10 3h4M10 21h4"/>',
    e8c8: '<rect x="9" y="9" width="11.5" height="11.5" rx="2.5"/><path d="M5.5 15H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v.5"/>',
    e77f: '<rect x="5" y="4.5" width="14" height="16.5" rx="2.5"/><rect x="9" y="2.5" width="6" height="4" rx="1.3"/>',
    f0e3: '<rect x="5" y="4.5" width="14" height="16.5" rx="2.5"/><rect x="9" y="2.5" width="6" height="4" rx="1.3"/><path d="M8.5 11h7M8.5 14h7M8.5 17h4"/>',
    e722: '<path d="M4 7.5h3l1.6-2.5h6.8L17 7.5h3a1 1 0 0 1 1 1V18a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V8.5a1 1 0 0 1 1-1Z"/><circle cx="12" cy="13" r="3.4"/>',
    e8c6: '<circle cx="6.5" cy="18" r="2.6"/><circle cx="17.5" cy="18" r="2.6"/><path d="M8 15.9 16.5 3.5M16 15.9 7.5 3.5"/>',
    e8b3: '<rect x="3.5" y="3.5" width="17" height="17" rx="2" stroke-dasharray="3 2.6"/><rect x="8" y="8" width="8" height="8" rx="1"/>',
    e7a7: '<path d="M8.5 4.5 4 9l4.5 4.5M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>',
    e7a6: '<path d="M15.5 4.5 20 9l-4.5 4.5M20 9H9.5a5.5 5.5 0 0 0 0 11H13"/>',
    e71a: '<rect x="5" y="5" width="14" height="14" rx="2"/>',
    e76e: '<circle cx="12" cy="12" r="9"/><path d="M8 14.2a4.6 4.6 0 0 0 8 0M9 9.5v.01M15 9.5v.01"/>',
    e7c4: '<rect x="8" y="4" width="13" height="10.5" rx="2"/><path d="M5 9.5a2 2 0 0 0-2 2V18a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2"/>',
    e7c2: '<path d="M12 3v18M3 12h18M9.5 5.5 12 3l2.5 2.5M9.5 18.5 12 21l2.5-2.5M5.5 9.5 3 12l2.5 2.5M18.5 9.5 21 12l-2.5 2.5"/>',
    e713: '<path d="M4 7h9M18 7h2M4 17h2M11 17h9"/><circle cx="15.5" cy="7" r="2.4"/><circle cx="8.5" cy="17" r="2.4"/>',
    e70d: '<path d="m6 9.5 6 6 6-6"/>',
    e70e: '<path d="m6 14.5 6-6 6 6"/>',
    e76b: '<path d="m14.5 6-6 6 6 6"/>',
    e76c: '<path d="m9.5 6 6 6-6 6"/>',
    e750: '<path d="M9 5.5h10a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H9L3 12l6-6.5ZM12 9.7l4.6 4.6M16.6 9.7 12 14.3"/>',
    e751: '<path d="M20 6v5a3 3 0 0 1-3 3H5M9 10l-4 4 4 4"/>',
    e752: '<path d="M12 4 4.5 12h4v4.5h7V12h4L12 4ZM8.5 20h7"/>',
    full: outline + box(6, 13.5, 12), split: outline + box(6, 13.5, 3.5) + box(14.5, 13.5, 3.5),
    mini: outline + box(12.5, 12, 5.5, 4.5), pad: outline + box(6, 14, 5) + box(13, 14, 5),
    win: [[4, 4], [12.5, 4], [4, 12.5], [12.5, 12.5]].map(([x, y]) => `<rect class="f" x="${x}" y="${y}" width="7.5" height="7.5" rx=".6"/>`).join(''),
    left: '<rect x="7" y="3" width="10" height="18" rx="5"/><path class="f" d="M12 3a5 5 0 0 0-5 5v3h5Z"/>',
    right: '<rect x="7" y="3" width="10" height="18" rx="5"/><path class="f" d="M12 3a5 5 0 0 1 5 5v3h-5Z"/>',
  };
  const svg = name => `<svg viewBox="0 0 24 24" aria-hidden="true">${ICONS[name]}</svg>`;

  // ---- text -------------------------------------------------------------

  const NOTES = 'Backup of web-02 runs at 02:00.\nDisk on db-01 is 71 % full, order a larger one.\nRestart the queue after each deploy.\n\n';
  /// `a` and `c` are the two ends of the selection; the caret is at `c`.
  const doc = text => ({ text, a: text.length, c: text.length, undo: [], redo: [] });
  const docs = { notes: doc(NOTES), terminal: doc('') };
  const PROMPT = 'user@server:~$ ';
  let log = ['Type help, or try: theme ocean'];
  let app = 'notes', fixed = null, lastFix = null;
  const clips = ['ssh user@web-02', 'docker compose logs -f --tail 100', 'https://github.com/Kintoyyy/bramble'];
  const now = () => docs[app];
  const range = d => [Math.min(d.a, d.c), Math.max(d.a, d.c)];

  function replace(from, to, by) {
    const d = now();
    d.undo.push([d.text, d.c]);
    if (d.undo.length > 200) d.undo.shift();
    d.redo = [];
    d.text = d.text.slice(0, from) + by + d.text.slice(to);
    d.a = d.c = from + by.length;
    fixed = null;
  }
  const insert = s => replace(...range(now()), s);

  function erase(forward) {
    const d = now(), [from, to] = range(d);
    if (from !== to) return replace(from, to, '');
    const chars = [...(forward ? d.text.slice(to) : d.text.slice(0, from))];
    const one = forward ? chars[0] : chars.at(-1);
    if (one) forward ? replace(from, from + one.length, '') : replace(from - one.length, from, '');
  }

  function step(way) {
    const d = now(), [from, to] = range(d);
    const line = d.text.lastIndexOf('\n', d.c - 1) + 1, end = d.text.indexOf('\n', d.c);
    let c = d.c;
    if (way === 'left') c = !keep() && from !== to ? from : Math.max(0, c - 1);
    if (way === 'right') c = !keep() && from !== to ? to : Math.min(d.text.length, c + 1);
    if (way === 'up') c = line ? Math.min(d.text.lastIndexOf('\n', line - 2) + 1 + (c - line), line - 1) : 0;
    if (way === 'down') c = end < 0 ? d.text.length : Math.min(end + 1 + (c - line), (d.text.indexOf('\n', end + 1) + 1 || d.text.length + 1) - 1);
    d.c = c;
    if (!keep()) d.a = c;
    lastFix = null;
  }
  const keep = () => state.select || state.shift > 0;

  function swap(from, to) {
    const d = now(), was = d[from].pop();
    if (!was) return;
    d[to].push([d.text, d.c]);
    [d.text, d.c] = was;
    d.a = d.c;
  }

  function show() {
    for (const name of ['notes', 'terminal']) {
      const d = docs[name], page = $(name), [from, to] = range(d);
      page.replaceChildren();
      if (name === 'terminal') {
        for (const l of log) {
          const at = l.startsWith(PROMPT) ? PROMPT.length : 0;
          if (at) make('b', '', page).textContent = PROMPT;
          page.append(l.slice(at) + '\n');
        }
        make('b', '', page).textContent = PROMPT;
      }
      const caret = () => make('span', 'caret', page);
      const put = (a, b) => {
        // A word that was just corrected lights up for a moment.
        if (fixed && name === 'notes' && fixed[0] >= a && fixed[1] <= b) {
          page.append(d.text.slice(a, fixed[0]));
          make('span', 'fixed', page).textContent = d.text.slice(...fixed);
          page.append(d.text.slice(fixed[1], b));
        } else page.append(d.text.slice(a, b));
      };
      put(0, from);
      if (d.c === from) caret();
      if (from !== to) make('mark', '', page).textContent = d.text.slice(from, to);
      if (d.c !== from) caret();
      put(to, d.text.length);
      const at = page.querySelector('.caret');
      if (at.offsetTop + 34 > page.scrollTop + page.clientHeight) page.scrollTop = at.offsetTop + 40 - page.clientHeight;
      if (at.offsetTop < page.scrollTop) page.scrollTop = at.offsetTop - 10;
    }
    suggest();
  }

  // ---- words ------------------------------------------------------------

  const words = [...new Set(BRAMBLE.words.split(' '))];
  const rank = new Map(words.map((w, i) => [w.toLowerCase(), i]));
  const spots = new Map();
  for (const k of BRAMBLE.modes.full.keys) if (k.c) spots.set(k.c, [k.r[0] + k.r[2] / 2, k.r[1] + k.r[3] / 2]);
  const slip = (a, b) => {
    if (a === b) return 0;
    const [p, q] = [spots.get(a), spots.get(b)];
    return p && q && Math.hypot(p[0] - q[0], p[1] - q[1]) < 90 ? 0.45 : 1;
  };

  /// How much has to go wrong for `typed` to come out instead of `word`.
  function distance(typed, word, most) {
    let before, row = Array.from({ length: word.length + 1 }, (_, i) => i * 0.8);
    for (let i = 1; i <= typed.length; i++) {
      const next = [i * 0.8];
      for (let j = 1; j <= word.length; j++) {
        // A missing second letter, as in "adress", is easily overlooked.
        const missing = j > 1 && word[j - 1] === word[j - 2] ? 0.4 : 0.8;
        next[j] = Math.min(row[j - 1] + slip(typed[i - 1], word[j - 1]), row[j] + 0.8, next[j - 1] + missing);
        if (i > 1 && j > 1 && typed[i - 1] === word[j - 2] && typed[i - 2] === word[j - 1]) next[j] = Math.min(next[j], before[j - 2] + 0.3);
      }
      if (Math.min(...next) > most) return Infinity;
      [before, row] = [row, next];
    }
    return row[word.length];
  }

  /// The word before the caret and what it could be. `sure` is what Space puts there.
  function guess() {
    const d = now();
    if (app !== 'notes' || d.a !== d.c || !BRAMBLE.modes) return null;
    const typed = d.text.slice(0, d.c).match(/(?:^|\s)(\S+)$/)?.[1];
    if (!typed || !/^[a-z][a-z;[\]']*$/i.test(typed) || typed.length < 2) return null;
    const low = typed.toLowerCase(), known = rank.has(low), most = low.length < 5 ? 1 : 1.7;
    const found = [];
    for (const [w, i] of rank) {
      if (w === low) continue;
      const starts = w.startsWith(low) && low.length > 2;
      if (!starts && (known || Math.abs(w.length - low.length) > 1)) continue;
      const far = starts ? 0.75 : distance(low, w, most);
      if (far <= most) found.push({ word: words[i], starts, far, score: far + i / words.length * 0.4 });
    }
    found.sort((x, y) => x.score - y.score);
    const like = w => /^[A-Z]/.test(typed) ? w[0].toUpperCase() + w.slice(1) : w;
    const best = found[0];
    return { typed, others: found.slice(0, 2).map(f => like(f.word)), sure: !known && best && !best.starts && best.far < 1 && low.length > 2 ? like(best.word) : null };
  }

  function suggest() {
    const g = state.bare === null ? null : guess(), on = !!g && g.others.length > 0;
    strip.replaceChildren();
    if (on) for (const w of [g.typed, ...g.others]) {
      const e = make('span', w === (g.sure ?? g.typed) ? 'best' : '', strip);
      e.textContent = w;
      e.dataset.word = w;
    }
    strip.classList.toggle('on', on);
    board.classList.toggle('typing', on);
  }

  function useWord(w, space) {
    const d = now(), g = guess();
    if (!g) return;
    const from = d.c - g.typed.length;
    replace(from, d.c, w + (space ? ' ' : ''));
    if (w !== g.typed) {
      fixed = [from, from + w.length];
      lastFix = { from, typed: g.typed, end: d.c };
    }
  }

  // ---- terminal ---------------------------------------------------------

  const COMMANDS = {
    help: () => 'theme <name>   mode full|split|mini   ls   uptime   echo   clear',
    ls: () => 'backups  deploy.sh  docker-compose.yml  logs',
    uptime: () => `up ${Math.max(1, Math.round(performance.now() / 60000))} min, 1 user (you)`,
    echo: rest => rest,
    clear: () => { log = []; },
    theme: rest => {
      const t = BRAMBLE.themes.find(t => t.name.toLowerCase() === rest.toLowerCase());
      if (!t) return 'Themes: ' + BRAMBLE.themes.map(t => t.name.toLowerCase()).join(' ');
      setTheme(t.name);
      return `This page now wears ${t.name}.`;
    },
    mode: rest => ['full', 'split', 'mini'].includes(rest) ? (setMode(rest), `Switched to ${rest}.`) : 'Modes: full split mini',
  };

  function run() {
    const d = docs.terminal, line = d.text.trim(), [name, ...rest] = line.split(/\s+/);
    log.push(PROMPT + d.text);
    docs.terminal = doc('');
    if (!name) return;
    const known = Object.hasOwn(COMMANDS, name);
    const said = known ? COMMANDS[name](rest.join(' ')) : `${name}: command not found. Nothing was corrected, just as it should be.`;
    if (said) log.push(said);
    log = log.slice(-60);
  }

  function open(name) {
    if (name === 'bramble') return state.away ? hide(false) : hide(true);
    app = name;
    for (const w of desk.children) w.hidden = w.dataset.app !== name;
    mark();
    show();
  }
  const mark = () => document.querySelectorAll('[data-open]').forEach(b => b.classList.toggle('on', b.dataset.open === app || (b.dataset.open === 'bramble' && !state.away)));

  // ---- the board --------------------------------------------------------

  const state = { mode: 'full', bare: false, away: false, clips: false, select: false, shift: 0, caps: 0, ctrl: 0, alt: 0, fn: 0, win: 0, at: { x: 0, y: 0 } };
  const keys = new Map();
  let map = null, scale = 1, theme = null;
  const strip = make('div', 'strip'), caption = make('div', 'caption'), clipList = make('div', 'clips');
  const pad = make('div', 'pad'), wheel = make('div', 'wheel'), left = make('div', 'mouse'), right = make('div', 'mouse'), grip = make('div', 'grip');
  const glow = make('i', '', pad);
  wheel.innerHTML = `${svg('e70e')}<svg viewBox="0 0 24 24"><path d="M3 6h18M3 12h18M3 18h18"/></svg>${svg('e70d')}`;
  left.innerHTML = svg('left');
  right.innerHTML = svg('right');

  const kind = k => k.id.split('.')[0];
  const CONTROLS = ['full', 'split', 'mini', 'trackpad', 'settings', 'hide', 'navigate', 'clipboard'];

  function put(e, r) {
    e.classList.toggle('gone', !r);
    if (!r) return;
    e.style.transform = `translate(${r[0]}px, ${r[1]}px)`;
    e.style.width = r[2] + 'px';
    e.style.height = r[3] + 'px';
  }

  function build(k) {
    const what = kind(k), e = make('div', 'k');
    if (k.bar) e.classList.add('tool');
    else if (!k.c && what !== 'vk32') e.classList.add('special');
    if (what === 'vk13') e.classList.add('enter');
    if (what.startsWith('stop')) e.classList.add('stop');
    keys.set(k.id, e);
    return e;
  }

  function label(k, e) {
    const up = (state.shift > 0) !== (state.caps > 0) && k.c && k.c >= 'a' && k.c <= 'z';
    const icon = k.i || (['full', 'split', 'mini', 'pad', 'win'].includes(k.t) ? k.t : '');
    const other = state.fn && k.f;
    const main = icon ? svg(icon) : `<span></span>`;
    const small = k.s && !other ? '<small></small>' : '';
    if (e.dataset.shown === icon + up + other + k.t) return;
    e.dataset.shown = icon + up + other + k.t;
    e.innerHTML = small + main;
    if (small) e.firstChild.textContent = k.s;
    if (!icon) e.querySelector('span').textContent = other ? k.f : up ? k.t.toUpperCase() : k.t || '';
  }

  /// Puts everything where it is in this mode. The same key slides to its new place.
  function arrange() {
    const name = state.mode + (state.bare ? '_bare' : '');
    map = BRAMBLE.modes[name];
    board.style.width = map.w + 'px';
    board.style.height = map.h + 'px';
    const here = new Set();
    for (const k of map.keys) {
      const e = keys.get(k.id) ?? build(k);
      here.add(k.id);
      put(e, k.r);
      label(k, e);
      const mid = k.r[0] + k.r[2] / 2;
      e.classList.toggle('under', !!k.bar && mid > map.strip[0] && mid < map.strip[0] + map.strip[2]);
    }
    for (const [id, e] of keys) if (!here.has(id)) e.classList.add('gone');
    const side = map.pad && state.clips;
    put(pad, side ? null : map.pad);
    put(left, side ? null : map.left);
    put(right, side ? null : map.right);
    put(wheel, side ? null : map.wheel);
    put(strip, map.strip);
    grip.hidden = !map.grip;
    if (map.grip) put(grip, map.grip);
    const free = state.mode === 'mini' ? [0, 0, 0, 0] : [682, 5, 200, 44];
    put(caption, free);
    // The clipboard takes the place of the trackpad.
    const r = map.pad && [map.left[0], map.pad[1], map.w - 7 - map.left[0], (state.mode === 'mini' ? map.pad[3] : map.left[1] + map.left[3] - map.pad[1])];
    if (r) put(clipList, state.mode === 'split' ? [r[0], r[1], map.wheel[0] + map.wheel[2] - r[0], r[3]] : r);
    clipList.classList.toggle('on', !!side);
    lights();
    fit();
  }

  const narrow = () => screen.clientWidth < 620;

  function fit() {
    const w = screen.clientWidth, floating = state.mode === 'mini' && !narrow();
    scale = floating ? Math.min(0.72, w * 0.5 / map.w) : w / map.w;
    board.style.scale = scale;
    board.style.transformOrigin = '0 100%';
    board.classList.toggle('floating', floating);
    board.classList.toggle('away', state.away);
    const home = floating ? { x: w - map.w * scale - 18, y: -14 } : { x: 0, y: 0 };
    if (!floating || !state.moved) state.at = home;
    if (!state.away) board.style.translate = `${state.at.x}px ${state.at.y}px`;
    else board.style.translate = '';
    const used = floating || state.away ? 0 : map.h * scale;
    screen.style.setProperty('--used', 42 + used + 'px');
    requestAnimationFrame(show);
  }

  function lights() {
    const on = {
      [state.mode]: true, trackpad: !state.bare, clipboard: state.clips, select: state.select,
      shift: state.shift, ctrl: state.ctrl, alt: state.alt, fn: state.fn, win: state.win, vk20: state.caps,
    };
    for (const k of map.keys) {
      const e = keys.get(k.id), what = kind(k);
      e.classList.toggle('on', !!on[what]);
      e.classList.toggle('locked', on[what] === 2);
      label(k, e);
    }
  }

  const listeners = [];
  const tell = () => listeners.forEach(f => f(state, theme));

  function setMode(mode) {
    state.mode = mode;
    state.moved = false;
    state.away = false;
    arrange();
    mark();
    tell();
  }
  function hide(away) {
    state.away = away;
    fit();
    mark();
  }
  function setTheme(name) {
    theme = BRAMBLE.themes.find(t => t.name === name) ?? BRAMBLE.themes[0];
    board.classList.remove('flat', 'frosted', 'clear', 'sculpted');
    board.classList.add(theme.style);
    tell();
  }

  function say(text) {
    caption.textContent = text;
    caption.classList.add('on');
    clearTimeout(say.timer);
    say.timer = setTimeout(() => caption.classList.remove('on'), 1400);
  }

  function copy(cut) {
    const d = now(), [from, to] = range(d), text = d.text.slice(from, to);
    if (!text) return;
    if (clips[0] !== text) clips.unshift(text);
    clips.length = Math.min(clips.length, 8);
    if (cut) replace(from, to, '');
    d.a = d.c;
    state.select = false;
  }

  function openClips(on) {
    state.clips = on && !!map.pad;
    clipList.replaceChildren(...clips.map(c => Object.assign(document.createElement('p'), { textContent: c })));
    arrange();
  }

  const TOOLS = {
    select: () => { state.select = !state.select; },
    copy: () => copy(false),
    cut: () => copy(true),
    paste: () => { insert(clips[0] ?? ''); state.select = false; },
    clipboard: () => { if (state.bare) state.bare = false; openClips(!state.clips); },
    'select all': () => { const d = now(); d.a = 0; d.c = d.text.length; },
    undo: () => swap('undo', 'redo'),
    redo: () => swap('redo', 'undo'),
    'stop (ctrl+c)': () => { if (app === 'terminal') { log.push(PROMPT + docs.terminal.text + '^C'); docs.terminal = doc(''); } },
    emoji: () => insert('🙂'),
    'switch app': () => open(app === 'notes' ? 'terminal' : 'notes'),
    screenshot: () => screen.animate([{ filter: 'brightness(1.8)' }, { filter: 'none' }], 380),
    trackpad: () => { state.bare = !state.bare; state.clips = false; arrange(); },
    settings: () => $('themes-title').scrollIntoView({ block: 'center', behavior: calm.matches ? 'auto' : 'smooth' }),
    hide: () => hide(true),
    full: () => setMode('full'), split: () => setMode('split'), mini: () => setMode('mini'),
  };

  /// Like the real one: a tap is for the next key, a second tap locks.
  const sticky = m => { state[m] = state[m] === 0 ? 1 : state[m] === 1 ? 2 : 0; };
  function spend() {
    for (const m of ['shift', 'ctrl', 'alt', 'fn', 'win']) if (state[m] === 1) state[m] = 0;
  }

  function type(c) {
    state.select = false;
    lastFix = null;
    if (state.ctrl) {
      ({ a: TOOLS['select all'], c: app === 'terminal' ? TOOLS['stop (ctrl+c)'] : TOOLS.copy, v: TOOLS.paste, x: TOOLS.cut, z: TOOLS.undo, y: TOOLS.redo })[c.toLowerCase()]?.();
    } else if (!state.alt && !state.win) insert(c);
  }

  function charOf(k) {
    if (state.fn && k.f) return k.f;
    if (k.c >= 'a' && k.c <= 'z') return (state.shift > 0) !== (state.caps > 0) ? k.c.toUpperCase() : k.c;
    return state.shift && k.s ? k.s : k.c;
  }

  function press(k) {
    const what = kind(k);
    if (['shift', 'ctrl', 'alt', 'fn', 'win'].includes(what)) sticky(what);
    else if (k.bar && (k.n || k.t)) {
      const name = what || k.t.toLowerCase();
      if (name === 'navigate') say('In the app: back, tabs, find');
      else if (k.n) say(k.n);
      TOOLS[name]?.();
    } else if (k.c) {
      type(charOf(k));
      spend();
    } else switch (what) {
      case 'vk32': space(); spend(); break;
      case 'vk8': back(); spend(); break;
      case 'vk46': erase(true); break;
      case 'vk13': enter(); break;
      case 'vk20': state.caps = state.caps ? 0 : 2; break;
      case 'vk37': step('left'); break;
      case 'vk38': step('up'); break;
      case 'vk39': step('right'); break;
      case 'vk40': step('down'); break;
      case 'vk9': if (app === 'notes') insert('\t'); break;
      case 'vk27': state.select = false; now().a = now().c; break;
    }
    lights();
    show();
  }

  function space() {
    const g = guess();
    state.select = false;
    if (g?.sure) useWord(g.sure, true);
    else { insert(' '); lastFix = null; }
  }
  function back() {
    const f = lastFix, d = now();
    lastFix = null;
    // Right after a correction this brings back what was typed, and it stays.
    if (f && f.end === d.c) {
      replace(f.from, d.c, f.typed + ' ');
      rank.set(f.typed.toLowerCase(), words.push(f.typed) - 1);
    } else erase(false);
  }
  const enter = () => { if (app === 'terminal') run(); else { insert('\n'); lastFix = null; } };

  // ---- the pointer ------------------------------------------------------

  const mouse = { x: 0.5, y: 0.2 };
  let over = null;
  function movePointer(dx, dy) {
    const w = screen.clientWidth, h = screen.clientHeight;
    mouse.x = Math.min(1, Math.max(0, mouse.x + dx / w));
    mouse.y = Math.min(1, Math.max(0, mouse.y + dy / h));
    pointer.style.transform = `translate(${mouse.x * w - 2}px, ${mouse.y * h - 1}px)`;
    pointer.style.opacity = 1;
    clearTimeout(movePointer.timer);
    movePointer.timer = setTimeout(() => { pointer.style.opacity = 0; over?.classList.remove('over'); }, 3000);
    const r = screen.getBoundingClientRect();
    const under = document.elementFromPoint(r.left + mouse.x * w, r.top + mouse.y * h);
    const b = under?.closest('.taskbar button') ?? null;
    if (b !== over) { over?.classList.remove('over'); b?.classList.add('over'); over = b; }
    return under;
  }
  function click(which) {
    const under = movePointer(0, 0);
    pointer.animate([{ scale: 0.8 }, { scale: 1 }], 200);
    if (which === 'right') return say('Right-click');
    under?.closest('.taskbar button')?.click();
  }
  const scroll = dy => { $(app).scrollTop += dy; };

  // ---- fingers ----------------------------------------------------------

  const touches = new Map();
  /// From the page to the board's own units.
  function local(e) {
    const r = board.getBoundingClientRect();
    return [(e.clientX - r.left) / scale, (e.clientY - r.top) / scale];
  }
  const inside = (r, x, y, slack = 0) => r && x >= r[0] - slack && x < r[0] + r[2] + slack && y >= r[1] - slack && y < r[1] + r[3] + slack;
  function nearest(x, y) {
    let best = null, far = 14;
    for (const k of map.keys) {
      const [kx, ky, w, h] = k.r;
      const d = Math.hypot(Math.max(kx - x, 0, x - kx - w), Math.max(ky - y, 0, y - ky - h));
      if (d < far) [best, far] = [k, d];
    }
    return best;
  }

  function down(id, x, y) {
    const t = { x, y, x0: x, y0: y, at: performance.now(), moved: false };
    touches.set(id, t);
    if (strip.classList.contains('on') && inside(map.strip, x, y)) {
      const part = strip.children[Math.floor((x - map.strip[0]) / map.strip[2] * strip.children.length)];
      t.word = part?.dataset.word;
      return;
    }
    if (map.pad && !state.clips) {
      if (inside(map.pad, x, y)) { t.what = 'pad'; light(x, y, true); return movePointer(0, 0); }
      if (inside(map.wheel, x, y, 6)) { t.what = 'wheel'; return wheel.classList.add('on'); }
      for (const [r, e, side] of [[map.left, left, 'left'], [map.right, right, 'right']]) {
        if (inside(r, x, y, 3)) { t.release = e; e.classList.add('down'); return click(side); }
      }
    }
    if (map.grip && inside(map.grip, x, y)) { t.what = 'grip'; return; }
    const k = nearest(x, y);
    if (!k) return;
    t.key = k;
    t.release = keys.get(k.id);
    t.release.classList.add('down');
    const what = kind(k);
    if (what === 'vk32') t.what = 'space';
    // Those that move things around wait until the finger is gone.
    else if (k.bar && CONTROLS.includes(what)) t.what = 'control';
    else press(k);
    if (!k.bar && !['shift', 'ctrl', 'alt', 'fn', 'win', 'vk20', 'vk13', 'vk27'].includes(what)) t.timer = setTimeout(() => held(t), HOLD);
  }

  function held(t) {
    const others = t.key.h;
    if (others && !state.ctrl && !state.fn) {
      const up = charOf(t.key) !== t.key.c && !t.key.s;
      const all = [...others].map(c => up && c.toUpperCase().length === 1 ? c.toUpperCase() : c), w = Math.max(50, t.key.r[2]);
      const popup = make('div', 'popup');
      popup.innerHTML = all.map(() => `<span style="width:${w}px"></span>`).join('');
      all.forEach((c, i) => { popup.children[i].textContent = c; });
      const from = Math.min(Math.max(4, t.key.r[0] - 4), map.w - all.length * w - 12);
      popup.style.left = from + 'px';
      popup.style.top = t.key.r[1] - 70 + 'px';
      t.popup = { e: popup, all, from, w };
      return choose(t, t.x, t.y);
    }
    if (t.what === 'space') { t.typed = true; space(); show(); } else press(t.key);
    t.timer = setTimeout(() => held(t), REPEAT);
  }

  function choose(t, x, y) {
    const p = t.popup, low = y > t.key.r[1] + t.key.r[3];
    const i = Math.min(p.all.length - 1, Math.max(0, Math.floor((x - p.from - 4) / p.w)));
    p.pick = low ? null : p.all[i];
    [...p.e.children].forEach((e, n) => e.classList.toggle('best', !low && n === i));
  }

  function light(x, y, on) {
    if (on) { glow.style.left = x - map.pad[0] + 'px'; glow.style.top = y - map.pad[1] + 'px'; }
    glow.classList.toggle('on', on);
  }

  function move(id, x, y) {
    const t = touches.get(id);
    if (!t) return;
    const dx = x - t.x, dy = y - t.y;
    if (!t.moved && Math.hypot(x - t.x0, y - t.y0) < 8) return;
    t.moved = true;
    [t.x, t.y] = [x, y];
    const pads = [...touches.values()].filter(t => t.what === 'pad').length;
    if (t.popup) choose(t, x, y);
    else if (t.what === 'pad') {
      light(x, y, true);
      if (pads > 1) scroll(-dy * 0.8);
      else movePointer(dx * scale * 1.7, dy * scale * 1.7);
    } else if (t.what === 'wheel') scroll(dy * 2);
    else if (t.what === 'grip' && board.classList.contains('floating')) {
      const w = screen.clientWidth, h = screen.clientHeight - 42;
      state.moved = true;
      state.at.x = Math.min(w - map.w * scale, Math.max(0, state.at.x + dx * scale));
      state.at.y = Math.min(0, Math.max(map.h * scale - h, state.at.y + dy * scale));
      board.style.transition = 'none';
      board.style.translate = `${state.at.x}px ${state.at.y}px`;
      // The board has moved under the finger.
      [t.x, t.y] = [x - dx, y - dy];
    } else if (t.what === 'space' && !t.typed) {
      clearTimeout(t.timer);
      t.slid = (t.slid ?? 0) + dx;
      while (Math.abs(t.slid) > 15) { step(t.slid > 0 ? 'right' : 'left'); t.slid -= Math.sign(t.slid) * 15; show(); }
    }
  }

  function up(id, cancelled) {
    const t = touches.get(id);
    if (!t) return;
    touches.delete(id);
    clearTimeout(t.timer);
    t.release?.classList.remove('down');
    board.style.transition = '';
    if (t.popup) {
      t.popup.e.remove();
      if (t.popup.pick && !cancelled) { erase(false); insert(t.popup.pick); show(); }
      return;
    }
    if (t.what === 'pad') {
      light(0, 0, false);
      if (!t.moved && !cancelled && performance.now() - t.at < 260) click('left');
    }
    if (t.what === 'wheel') wheel.classList.remove('on');
    if (cancelled) return;
    if (t.word) { useWord(t.word, true); show(); }
    if (t.what === 'space' && !t.typed && !t.slid) press(t.key);
    if (t.what === 'control') press(t.key);
  }

  // ---- real fingers and keys --------------------------------------------

  const stop = () => { turn++; finger.classList.remove('near', 'on'); up('demo', true); };
  board.addEventListener('pointerdown', e => {
    if (e.button) return;
    stop();
    e.preventDefault();
    screen.focus({ preventScroll: true });
    if (e.target.closest('.clips')) return;
    board.setPointerCapture(e.pointerId);
    down(e.pointerId, ...local(e));
  });
  board.addEventListener('pointermove', e => { if (touches.has(e.pointerId)) move(e.pointerId, ...local(e)); });
  board.addEventListener('pointerup', e => up(e.pointerId));
  board.addEventListener('pointercancel', e => up(e.pointerId, true));
  board.addEventListener('contextmenu', e => e.preventDefault());
  clipList.addEventListener('click', e => {
    const p = e.target.closest('p');
    if (!p) return;
    insert(p.textContent);
    openClips(false);
    show();
  });
  document.querySelectorAll('[data-open]').forEach(b => b.addEventListener('click', e => { if (e.isTrusted) stop(); open(b.dataset.open); }));

  screen.tabIndex = 0;
  screen.setAttribute('role', 'application');
  screen.setAttribute('aria-label', 'Bramble demo: a small tablet with a notes app and a terminal. Type with your own keyboard. Press Escape, then Tab, to leave.');
  const CODES = { Space: 'vk32', Enter: 'vk13', Backspace: 'vk8', Delete: 'vk46', ArrowLeft: 'vk37', ArrowUp: 'vk38', ArrowRight: 'vk39', ArrowDown: 'vk40' };
  screen.addEventListener('keydown', e => {
    if (e.ctrlKey || e.metaKey || e.altKey || e.key === 'Tab') return;
    const code = CODES[e.code];
    const k = map.keys.find(k => code ? kind(k) === code : k.c === e.key.toLowerCase() || k.s === e.key);
    if (!code && [...e.key].length !== 1) return;
    e.preventDefault();
    stop();
    if (k) {
      const b = keys.get(k.id);
      b.classList.add('down');
      setTimeout(() => b.classList.remove('down'), 110);
    }
    if (code) press({ id: code + '.0' });
    else { type(e.key); lights(); show(); }
  });

  // ---- demonstrations ---------------------------------------------------

  let turn = 0;
  /// A finger that does things by itself. It stops as soon as a real one comes.
  function actor() {
    const mine = ++turn, going = () => { if (mine !== turn) throw 'stopped'; };
    const place = (x, y) => {
      const s = screen.getBoundingClientRect(), b = board.getBoundingClientRect();
      finger.style.translate = `${b.left - s.left + x * scale}px ${b.top - s.top + y * scale}px`;
    };
    const mid = r => [r[0] + r[2] / 2, r[1] + r[3] / 2];
    const me = {
      async rest(ms) { await wait(ms); going(); },
      async to(x, y, ms = 170) { finger.classList.add('near'); place(x, y); await me.rest(ms); },
      async tap(x, y, ms = 60) {
        await me.to(x, y);
        finger.classList.add('on');
        down('demo', x, y);
        await me.rest(ms);
        up('demo');
        finger.classList.remove('on');
        await me.rest(35);
      },
      key: id => map.keys.find(k => k.id === id),
      async hit(id, ms) { const k = me.key(id + '.0'); if (k) await me.tap(...mid(k.r), ms); },
      async text(s) {
        for (const c of s) {
          const k = c === ' ' ? me.key('vk32.0') : c === '\n' ? me.key('vk13.0') : map.keys.find(k => k.c === c);
          // On the small keyboard some characters are elsewhere.
          if (k) await me.tap(...mid(k.r), 45); else { type(c); show(); }
        }
      },
      async slide(from, to, ms, steps = 26) {
        await me.to(...from, 260);
        finger.classList.add('on');
        finger.style.transitionDuration = '0s';
        down('demo', ...from);
        for (let i = 1; i <= steps; i++) {
          const p = i / steps, ease = p * p * (3 - 2 * p);
          const at = [from[0] + (to[0] - from[0]) * ease, from[1] + (to[1] - from[1]) * ease];
          place(...at);
          move('demo', ...at);
          await me.rest(ms / steps);
        }
        up('demo');
        finger.classList.remove('on');
        finger.style.transitionDuration = '';
      },
      end() { finger.classList.remove('near', 'on'); },
    };
    return me;
  }

  const fresh = async (me, name = 'notes', mode) => {
    for (const m of ['shift', 'ctrl', 'alt', 'fn', 'win', 'caps']) state[m] = 0;
    state.select = false;
    if (state.clips) openClips(false);
    if (state.away) hide(false);
    if (state.bare) TOOLS.trackpad();
    if (mode && mode !== state.mode) { setMode(mode); await me.rest(650); }
    if (app !== name) open(name);
    if (name === 'notes') docs.notes = doc(NOTES);
    lastFix = null;
    show();
    await me.rest(250);
  };
  const usual = () => narrow() ? 'mini' : 'full';

  const SCENES = {
    typo: { title: 'Fix a typo', say: 'A typo is fixed when you press Space. Backspace brings your own spelling back.', async play(me) {
      await fresh(me, 'notes', usual());
      await me.text('my keyvoard ');
      await me.rest(700);
      await me.text('fixes tupos ');
    } },
    hold: { title: 'Hold for accents', say: 'Hold a key and slide to the character you want.', async play(me) {
      await fresh(me, 'notes', usual());
      await me.text('one caf');
      const k = me.key('vk69.0'), [x, y] = [k.r[0] + k.r[2] / 2, k.r[1] + k.r[3] / 2];
      await me.to(x, y, 220);
      finger.classList.add('on');
      down('demo', x, y);
      await me.rest(HOLD + 420);
      const i = [...k.h].indexOf('é'), at = Math.max(4, k.r[0] - 4) + 4 + (i + 0.5) * Math.max(50, k.r[2]);
      await me.to(at, k.r[1] - 36, 480);
      move('demo', at, k.r[1] - 36);
      await me.rest(420);
      up('demo');
      finger.classList.remove('on');
    } },
    split: { title: 'Split for thumbs', say: 'Every key slides to the edge nearest its thumb. The offsets between rows stay.', async play(me) {
      await fresh(me, 'notes', usual());
      await me.hit('split', 90);
      await me.rest(900);
      await me.text('both hands type ');
    } },
    pointer: { title: 'Use the trackpad', say: 'The trackpad moves the pointer, and a tap clicks. It just opened the terminal.', async play(me) {
      await fresh(me, 'notes', state.mode === 'split' && !narrow() ? 'split' : usual());
      Object.assign(mouse, { x: 0.3, y: 0.15 });
      movePointer(0, 0);
      const r = map.pad, s = screen.getBoundingClientRect(), b = document.querySelector('[data-open=terminal]').getBoundingClientRect();
      const need = [b.left + b.width / 2 - s.left - mouse.x * s.width, b.top + b.height / 2 - s.top - mouse.y * s.height].map(v => v / scale / 1.7);
      // Several strokes, as on any small trackpad.
      const n = Math.ceil(Math.max(Math.abs(need[0]) / (r[2] * 0.62), Math.abs(need[1]) / (r[3] * 0.62)));
      const part = need.map(v => v / n);
      const from = [r[0] + r[2] / 2 - part[0] / 2, r[1] + r[3] / 2 - part[1] / 2], to = [from[0] + part[0], from[1] + part[1]];
      for (let i = 0; i < n; i++) await me.slide(from, to, 420);
      // The first few units of every stroke are for telling it from a tap.
      const rest = [b.left + b.width / 2 - s.left - mouse.x * s.width, b.top + b.height / 2 - s.top - mouse.y * s.height];
      movePointer(...rest);
      await me.rest(220);
      await me.tap(...to, 60);
    } },
    scroll: { title: 'Scroll with one thumb', say: 'The slim strip scrolls while both hands hold the tablet.', async play(me) {
      await fresh(me, 'notes', usual());
      docs.notes = doc(Array.from({ length: 24 }, (_, i) => `${String(i + 1).padStart(2, '0')}  ${['Check the backups', 'Rotate the logs', 'Update web-02', 'Renew the certificate'][i % 4]}`).join('\n'));
      docs.notes.a = docs.notes.c = 0;
      show();
      await me.rest(300);
      const w = map.wheel, x = w[0] + w[2] / 2;
      await me.slide([x, w[1] + w[3] * 0.2], [x, w[1] + w[3] * 0.85], 1100, 44);
      await me.rest(250);
      await me.slide([x, w[1] + w[3] * 0.85], [x, w[1] + w[3] * 0.3], 800, 36);
    } },
    clips: { title: 'Open the clipboard', say: 'The clipboard opens where the trackpad was. Tap a clip and the trackpad is back.', async play(me) {
      await fresh(me, 'notes', usual());
      await me.hit('clipboard', 90);
      await me.rest(900);
      const p = clipList.children[Math.min(1, clipList.children.length - 1)], b = board.getBoundingClientRect(), r = p.getBoundingClientRect();
      await me.to((r.left - b.left + r.width / 2) / scale, (r.top - b.top + r.height / 2) / scale, 420);
      finger.classList.add('on');
      await me.rest(120);
      finger.classList.remove('on');
      p.click();
    } },
    terminal: { title: 'Work in a terminal', say: 'No corrections here, only what you press. This command changes the whole page. Try another theme.', async play(me) {
      await fresh(me, 'terminal', usual());
      docs.terminal = doc('');
      await me.text(theme.name === 'Ocean' ? 'theme sunset' : 'theme ocean');
      await me.rest(350);
      await me.hit('vk13', 90);
    } },
  };

  async function play(name) {
    const me = actor();
    listeners.scene?.(name);
    try {
      await SCENES[name].play(me);
      await me.rest(500);
      me.end();
    } catch (e) {
      if (e !== 'stopped') throw e;
    } finally {
      if (SCENES[name]) listeners.scene?.(null, name);
    }
  }

  // ---- begin ------------------------------------------------------------

  function start(name) {
    state.mode = usual();
    setTheme(name);
    arrange();
    mark();
    let was = narrow();
    new ResizeObserver(() => {
      if (was !== narrow()) { was = narrow(); state.mode = usual(); arrange(); tell(); } else fit();
    }).observe(screen);
  }

  return { start, play, stop, setMode, setTheme, SCENES, state, onChange: f => listeners.push(f), onScene: f => { listeners.scene = f; }, calm };
})();
