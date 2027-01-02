// Everything on the site can be read without this file. It moves the goat, plays the recording,
// opens and closes the feature list, fills in the prompts and points the buttons at the newest files.
const REPO = 'lofcgi/macheim';
const $ = (sel, root = document) => root.querySelector(sel), $$ = (sel, root = document) => [...root.querySelectorAll(sel)];
const said = $('.said'), still = matchMedia('(prefers-reduced-motion: reduce)');

// ---------- copy buttons ----------
for (const button of $$('[data-copy]')) {
  const label = button.textContent;
  button.addEventListener('click', async () => {
    const source = document.getElementById(button.dataset.copy);
    try {
      await navigator.clipboard.writeText(source.textContent);
      button.textContent = 'Copied'; said.textContent = 'Copied';
    } catch {
      source.hidden = false; getSelection().selectAllChildren(source); // the browser refused: select it, so Command-C works
      button.textContent = 'Press ⌘C'; said.textContent = 'Selected. Press Command C to copy.';
    }
    setTimeout(() => { button.textContent = label; said.textContent = ''; }, 2000);
  });
}

// ---------- the download button closes like a menu ----------
addEventListener('click', e => $$('.choose[open]').forEach(d => { if (!d.contains(e.target)) d.open = false; }));
addEventListener('keydown', e => { if (e.key === 'Escape') $$('.choose[open]').forEach(d => { d.open = false; $('summary', d).focus(); }); });

// ---------- on a phone, offer the page's address instead of a Mac app ----------
if (matchMedia('(hover: none) and (pointer: coarse)').matches) for (const menu of $$('.choose')) {
  const button = Object.assign(document.createElement('button'), { type: 'button', className: 'plank send', textContent: 'Send link to my Mac' });
  button.addEventListener('click', async () => {
    const url = location.origin + location.pathname;
    try {
      if (navigator.share) await navigator.share({ title: document.title, url });
      else { await navigator.clipboard.writeText(url); button.textContent = said.textContent = 'Link copied'; setTimeout(() => { button.textContent = 'Send link to my Mac'; said.textContent = ''; }, 2000); }
    } catch {} // the visitor closed the share sheet
  });
  menu.replaceWith(button);
}

// ---------- latest release ----------
const newer = (a, b) => { // is version a at least b?
  const [x, y] = [a, b].map(v => v.replace(/^v/, '').split(/[.-]/).map(n => parseInt(n, 10) || 0));
  for (let i = 0; i < 3; i++) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) > (y[i] ?? 0);
  return true;
};

async function latestRelease() {
  const key = 'macheim-release';
  try { const old = JSON.parse(sessionStorage.getItem(key)); if (old && Date.now() - old.at < 6e5) return old.release; } catch {}
  const reply = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, { headers: { Accept: 'application/vnd.github+json' } });
  if (!reply.ok) throw new Error(`GitHub answered ${reply.status}`);
  const { tag_name, published_at, html_url, assets } = await reply.json();
  const pick = end => { const a = assets.find(a => a.name.endsWith(end) && a.browser_download_url.startsWith(`https://github.com/${REPO}/`)); return a && { url: a.browser_download_url, size: a.size, sum: a.digest?.replace('sha256:', '') }; };
  const release = { tag: tag_name, date: published_at, page: html_url, arm: pick('_aarch64.dmg'), intel: pick('_x64.dmg') };
  try { sessionStorage.setItem(key, JSON.stringify({ at: Date.now(), release })); } catch {}
  return release;
}

const release = latestRelease().catch(() => null); // no answer: the links keep pointing to releases/latest

release.then(r => {
  if (!r) return;
  for (const arch of ['arm', 'intel']) {
    if (!r[arch]) continue;
    $$(`[data-arch="${arch}"]`).forEach(a => { a.href = r[arch].url; });
    $$(`[data-file="${arch}"]`).forEach(s => { s.textContent = `${s.textContent}, ${(r[arch].size / 1e6).toFixed(1)} MB`; });
    if (r[arch].sum) $$(`[data-sum="${arch}"]`).forEach(s => { s.textContent = r[arch].sum; });
  }
  if (r.arm?.sum && r.intel?.sum) $$('[data-sums]').forEach(e => { e.hidden = false; });
  $$('[data-release]').forEach(e => { const a = document.createElement('a'); a.href = r.page; a.textContent = `Version ${r.tag.replace(/^v/, '')}`; e.replaceChildren(a); });
  // text about a version that isn't out yet stays hidden until GitHub has it
  $$('[data-since]').forEach(e => { e.hidden = !newer(r.tag, e.dataset.since); });
  $$('[data-until]').forEach(e => { e.hidden = newer(r.tag, e.dataset.until); });
});

// ---------- downloads ----------
// the same number as in the README, for all versions together. No file or no number: nothing is shown
const downloads = $('[data-downloads]');
if (downloads) fetch('downloads.json').then(reply => reply.json()).then(({ message }) => {
  if (!/^\d[\d,]*$/.test(message)) return;
  downloads.textContent = `Downloaded ${message} times. `;
  downloads.hidden = false;
}).catch(() => {});

// ---------- the recording, and the goat that carries what it installs ----------
const video = $('.show video');
if (video) {
  const floor = $('.floor'), goat = $('.goat', floor), pause = $('.pause');
  // seconds in the recording: the mod is installed, the game is started
  const INSTALLED = 5.1, STARTED = 9.45; let now = '', wanted = !still.matches, seen = false;
  const act = what => { if (what === now) return; const first = !now; now = what;
    goat.className = `goat ${{ come: 'walk', idle: 'idle', load: 'load', leave: 'walk' }[what]}`; floor.className = `floor ${first && what === 'come' ? '' : what}${what === 'load' ? ' drop' : ''}`; };
  const follow = () => { const t = video.currentTime; act(t >= STARTED ? 'leave' : t >= INSTALLED ? 'load' : 'idle'); };
  const play = () => { if (wanted && seen) video.play().catch(() => {}); else video.pause(); pause.textContent = wanted ? 'Pause' : 'Play'; };
  video.controls = false; pause.hidden = false; video.addEventListener('timeupdate', follow);
  pause.addEventListener('click', () => { wanted = !wanted; play(); });
  still.addEventListener('change', () => { wanted = !still.matches; play(); });
  new IntersectionObserver(([e]) => { seen = e.isIntersecting; if (seen) video.preload = 'auto'; play(); }, { threshold: 0.35 }).observe(video);
  play();
}

// ---------- features: one open at a time ----------
const picks = $$('.picker [data-show]');
if (picks.length) {
  const goat = $('.picker .goat'); let turn;
  const show = name => {
    for (const b of picks) { const on = b.dataset.show === name; b.setAttribute('aria-expanded', on); document.getElementById(b.getAttribute('aria-controls')).hidden = !on; }
    $$('.picker [data-pic]').forEach(i => { i.hidden = i.dataset.pic !== name; });
    // the goat turns pink too, until the helper is in
    clearTimeout(turn); goat.className = `goat ${name === 'pink' ? 'pink' : 'idle'}`; if (name === 'pink') turn = setTimeout(() => { goat.className = 'goat idle'; }, 3200);
  };
  picks.forEach(b => b.addEventListener('click', () => show(b.dataset.show))); show(picks[0].dataset.show);
}

// ---------- the gate stays shut until the goat has seen to it ----------
const gate = $('.first-light');
if (gate && !still.matches) {
  gate.classList.add('shut');
  new IntersectionObserver(([e], me) => { if (e.isIntersecting) { gate.classList.replace('shut', 'ram'); me.disconnect(); } }, { threshold: 0.6 }).observe($('.way', gate));
}

// ---------- prompts ----------
const box = $('[data-prompts]');
if (box) (async () => {
  const list = $('.prompt-list', box), title = $('#prompt-title'), start = $('#prompt-start'), text = $('#prompt-text'), row = $('.row', box), all = $('[data-all]', box);
  const read = async file => {
    const reply = await fetch(`prompts/${file}`); if (!reply.ok) throw new Error(file);
    const [head, ...body] = (await reply.text()).split(/^---\s*$/m), full = body.join('---').trim();
    return { file, title: head.match(/^#\s+(.+)$/m)[1], start: head.match(/^>\s*(?!By )(.+)$/m)?.[1] ?? '', body: full };
  };
  const tag = (await release)?.tag, index = await (await fetch('prompts/index.json')).json();
  const prompts = (await Promise.all(index.filter(p => !p.since || (tag && newer(tag, p.since))).map(p => read(p.file).catch(() => null)))).filter(Boolean);
  if (!prompts.length) return;
  const show = (p, tell) => {
    title.textContent = p.title; start.textContent = p.start; text.textContent = p.body; row.hidden = false; all.href = `https://github.com/${REPO}/blob/main/site/prompts/${p.file}`;
    list.replaceChildren(...prompts.filter(o => o !== p).map(o => { const li = document.createElement('li'), b = document.createElement('button'); b.type = 'button'; b.textContent = o.title; b.addEventListener('click', () => show(o, true)); li.append(b); return li; }));
    if (tell) { said.textContent = `Showing: ${p.title}`; $('.plank', row).focus(); }
  };
  show(prompts[0]);
})().catch(() => {}); // for example when the page is opened as a file: the link to the folder stays
