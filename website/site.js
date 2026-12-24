{
  const CITIES = [
    ['Pinewick', 'pinewick', 'Hollow Pines. Red brick and slate in the middle of the forest, and the first city you come to. Scavs run the high street.'],
    ['Cinderbrook', 'cinderbrook', 'The Cinderlands. Foundries, coke ovens and terraces black with a century of soot. The Red Tide paint what they take.'],
    ['Port Merrow', 'port-merrow', 'The Merrow coast. Cranes over the docks, warehouses, and a union that still turns up for work.'],
    ['Saint Orrin', 'saint-orrin', 'The Orrin vale. Clay roofs climbing a hill inside the old walls, with the cathedral at the top. The Chapter rings the bells and keeps the gate.'],
    ['Fort Aldous', 'fort-aldous', 'The Marches. A garrison town in rings round a star-shaped fort. What stayed of the army is still in it.'],
    ['Queenswell', 'queenswell', 'The Wells. Pale stone terraces, a clock tower, and a grand avenue up to the old spa. The last clean water.'],
    ['Varnholt', 'varnholt', 'The Varn flats. Concrete tower blocks standing up out of the firs, with mountains behind. The Linemen want the lights back on.'],
    ['Sallowmere', 'sallowmere', 'The Sallow fen. A town going down into the marsh a street at a time. The Fenfolk know which ground holds.'],
  ];
  // What each key does, and which keys on the board that is.
  const KEYS = [
    ['WASD', 'Move', 'KeyW KeyA KeyS KeyD'], ['Shift', 'Sprint', 'ShiftLeft'], ['Space', 'Jump or climb', 'Space'], ['C', 'Crouch', 'KeyC'], ['V', 'Lie down', 'KeyV'], ['Caps Lock', 'Walk quietly', 'CapsLock'], ['Q, E', 'Lean', 'KeyQ KeyE'],
    ['Left mouse', 'Fire or swing', 'Mouse0'], ['Right mouse', 'Aim', 'Mouse2'], ['R', 'Reload', 'KeyR'], ['B', 'Change fire mode', 'KeyB'], ['T', 'Check the magazine', 'KeyT'], ['Y', 'Check the chamber', 'KeyY'], ['1, 2, 3', 'Guns', 'Digit1 Digit2 Digit3'], ['4 to 8', 'Whatever you put there', 'Digit4 Digit5 Digit6 Digit7 Digit8'], ['9', 'Hatchet', 'Digit9'], ['0', 'Pickaxe', 'Digit0'], ['H', 'Holster', 'KeyH'],
    ['F', 'Use, search, talk or drive', 'KeyF'], ['Tab', 'Inventory and crafting', 'Tab'], ['G', 'Build', 'KeyG'], ['J', 'Tasks', 'KeyJ'], ['M', 'Map', 'KeyM'], ['K', 'Workbench', 'KeyK'], ['N', 'Drop your backpack', 'KeyN'], ['F5', 'Save', 'F5'], ['F9', 'Load', 'F9'], ['Esc', 'Pause and settings', 'Escape'],
  ];
  // The board, a row at a time: [code, what's on it, how wide].
  const row = (keys) => [...keys].map((k) => [(/\d/.test(k) ? 'Digit' : 'Key') + k, k, 1]);
  const BOARD = [
    [['Escape', 'Esc', 1.5], ['F5', 'F5', 1], ['F9', 'F9', 1]],
    row('1234567890'),
    [['Tab', 'Tab', 1.5], ...row('QWERTYUIOP')],
    [['CapsLock', 'Caps', 1.8], ...row('ASDFGHJKL')],
    [['ShiftLeft', 'Shift', 2.3], ...row('ZXCVBNM')],
    [['Space', 'Space', 6]],
  ];
  const $ = (q) => document.querySelector(q);
  const still = matchMedia('(prefers-reduced-motion: reduce)');
  // Play something only while it's on the screen.
  const playing = new IntersectionObserver((list) => list.forEach(({ target: v, isIntersecting: on }) => {
    v.seen = on;
    if (on && !still.matches && v.src) v.play().catch(() => {}); else v.pause();
  }), { threshold: 0.15 });

  // --- What's moving behind the title.
  const SCENES = [['Port Merrow', 'port-merrow'], ['The road', 'road'], ['Saint Orrin', 'saint-orrin'], ['Pinewick, after dark', 'night'], ['Your colours', 'banner']];
  const stage = [...document.querySelectorAll('.hero > video')], scenes = $('.scenes');
  scenes.innerHTML = SCENES.map(([n]) => `<button type="button"><i></i>${n}</button>`).join('');
  let front = 0, scene = -1;
  const roll = (i) => {
    if (i === scene) return;
    scene = i;
    front = 1 - front;
    const v = stage[front], old = stage[1 - front];
    v.src = `media/${SCENES[i][1]}.mp4`;
    v.onplaying = () => { v.classList.add('on'); old.classList.remove('on'); setTimeout(() => { if (stage[front] === v) old.pause(); }, 900); };
    v.play().catch(() => {});
    [...scenes.children].forEach((b, k) => { b.setAttribute('aria-pressed', k === i); b.firstChild.style.transform = 'scaleX(0)'; });
  };
  stage.forEach((v) => {
    // (The next one starts a little before this one's over, so nothing stops.)
    v.addEventListener('timeupdate', () => {
      if (v !== stage[front] || !v.duration) return;
      scenes.children[scene].firstChild.style.transform = `scaleX(${Math.min(1, v.currentTime / (v.duration - 0.5))})`;
      if (v.currentTime > v.duration - 0.5) roll((scene + 1) % SCENES.length);
    });
  });
  scenes.addEventListener('click', (e) => { const b = e.target.closest('button'); if (b) roll([...scenes.children].indexOf(b)); });
  new IntersectionObserver(([s]) => {
    if (still.matches) return;
    if (!s.isIntersecting) stage.forEach((v) => v.pause()); else if (scene < 0) roll(0); else stage[front].play().catch(() => {});
  }).observe($('.hero'));

  // --- The trailer.
  const film = $('.screen');
  film.querySelector('button').addEventListener('click', () => { film.classList.add('on'); const v = film.firstElementChild; v.controls = true; v.play().catch(() => {}); v.focus(); });
  film.firstElementChild.addEventListener('play', () => film.classList.add('on'));

  // --- The cities: one fades into the next, and four of them move.
  const MOVING = ['port-merrow', 'saint-orrin', 'queenswell', 'fort-aldous'];
  const place = $('.place'), tabs = $('.places'), pics = [...place.querySelectorAll('img')], air = place.querySelector('video');
  let city = -1, top = 0;
  const show = (i) => {
    if (i === city) return;
    city = i;
    const [name, file, text] = CITIES[i];
    top = 1 - top;
    const p = pics[top];
    p.src = `shots/${file}.jpg`;
    p.alt = `${name}, in the game`;
    p.removeAttribute('aria-hidden');
    pics[1 - top].setAttribute('aria-hidden', 'true');
    const ready = () => { if (city === i) { p.classList.add('on'); pics[1 - top].classList.remove('on'); } };
    if (p.complete) ready(); else p.onload = ready;
    air.classList.remove('on');
    air.pause();
    if (MOVING.includes(file) && !still.matches) {
      air.src = `media/${file}.mp4`;
      air.onplaying = () => { if (city === i) air.classList.add('on'); };
      if (air.seen) air.play().catch(() => {});
    } else air.removeAttribute('src');
    place.querySelector('h3').textContent = name;
    place.querySelector('p').textContent = text;
    [...tabs.children].forEach((b, k) => { b.setAttribute('aria-selected', k === i); b.tabIndex = k === i ? 0 : -1; });
    const tab = tabs.children[i];
    tabs.scrollTo({ left: tab.offsetLeft - (tabs.clientWidth - tab.clientWidth) / 2, behavior: still.matches ? 'auto' : 'smooth' });
  };
  tabs.innerHTML = CITIES.map(([n, f]) => `<button type="button" role="tab" id="city-${f}">${n}</button>`).join('');
  tabs.addEventListener('click', (e) => { const i = [...tabs.children].indexOf(e.target); if (i >= 0) show(i); });
  const along = (by) => (city + by + CITIES.length) % CITIES.length;
  tabs.addEventListener('keydown', (e) => {
    const by = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (by) { show(along(by)); tabs.children[city].focus(); }
  });
  let swipe = null;
  place.addEventListener('pointerdown', (e) => { swipe = e.clientX; });
  place.addEventListener('pointerup', (e) => { const d = e.clientX - swipe; if (swipe !== null && Math.abs(d) > 50) show(along(d < 0 ? 1 : -1)); swipe = null; });
  $('[data-onmap]').addEventListener('click', () => {
    document.dispatchEvent(new CustomEvent('pick-city', { detail: CITIES[city][0] }));
    $('.chart').scrollIntoView({ block: 'center' });
  });
  document.addEventListener('city', (e) => show(CITIES.findIndex((c) => c[0] === e.detail)));
  show(3);
  playing.observe(air);
  document.querySelectorAll('[data-loop]').forEach((v) => playing.observe(v));

  // --- Swinging the axe and the pickaxe: real footage, a blow at a time.
  // [when each swing is over, when it lands after it starts, what it sounds like]
  const TOOLS = {
    axe: { ends: [0.6, 1.13, 1.67, 2.3], lands: 0.2, sounds: ['wood1', 'wood2', 'crack', 'fall'], say: ['Swing the axe', 'Again', "It's cracking", 'One more', 'Cut another'] },
    pick: { ends: [0.53, 1.07, 1.6, 2.13, 2.67, 3.6], lands: 0.22, sounds: ['stone1', 'stone2', 'stone1', 'stone2', 'stone1', 'rubble'], say: ['Swing the pickaxe', 'Again', "It's chipping", 'Keep going', 'Nearly', 'One more', 'Break another'] },
  };
  document.querySelectorAll('[data-tool]').forEach((f) => {
    const { ends, lands, sounds, say } = TOOLS[f.dataset.tool], v = f.querySelector('video'), b = f.querySelector('button');
    let hit = 0, busy = false;
    const heard = sounds.map((s) => { const a = new Audio(); a.preload = 'none'; a.src = `sounds/${s}.mp3`; return a; });
    const swing = async () => {
      if (busy) return;
      if (hit === ends.length) { hit = 0; v.currentTime = 0; b.textContent = say[0]; return; }
      busy = true;
      const end = ends[hit], a = heard[hit];
      try { await v.play(); } catch { busy = false; return; }
      setTimeout(() => { a.currentTime = 0; a.play().catch(() => {}); if (!still.matches) f.animate([{ transform: 'translate(0,0)' }, { transform: 'translate(3px,5px)' }, { transform: 'translate(-2px,-2px)' }, { transform: 'none' }], 160); }, lands * 1000);
      const look = () => {
        if (v.currentTime < end && !v.ended) { requestAnimationFrame(look); return; }
        v.pause();
        hit++;
        busy = false;
        b.textContent = say[hit];
      };
      look();
    };
    b.addEventListener('click', swing);
    v.addEventListener('click', swing);
  });

  // --- Numbers that count up when you get to them.
  if (!still.matches) {
    const count = new IntersectionObserver((list) => list.forEach((s) => {
      if (!s.isIntersecting) return;
      count.unobserve(s.target);
      const all = +s.target.textContent, start = performance.now();
      const step = (now) => { const t = Math.min(1, Math.max(0, (now - start) / 1100)); s.target.textContent = Math.round(all * (1 - (1 - t) ** 3)); if (t < 1) requestAnimationFrame(step); };
      requestAnimationFrame(step);
    }), { threshold: 0.6 });
    document.querySelectorAll('.count dd').forEach((d) => count.observe(d));
  }

  $('.keys dl').innerHTML = KEYS.map(([k, t]) => `<div><dt>${k}</dt><dd>${t}</dd></div>`).join('');

  // --- The keyboard: press a key, or tap one.
  const board = $('.board'), told = $('.told');
  const does = new Map(KEYS.flatMap(([, t, codes]) => codes.split(' ').map((c) => [c, t])));
  board.querySelector('.rows').innerHTML = BOARD.map((r) => `<div>${r.map(([c, n, w]) => `<button type="button" data-key="${c}" style="flex-grow:${w}"${does.has(c) ? ` aria-label="${n}: ${does.get(c)}"` : ' disabled'}>${n}</button>`).join('')}</div>`).join('');
  const press = (code) => {
    if (!does.has(code)) return;
    board.querySelectorAll('.lit').forEach((b) => b.classList.remove('lit'));
    // Everything that does the same thing lights up with it.
    const [k, t, codes] = KEYS.find((x) => x[2].split(' ').includes(code));
    codes.split(' ').forEach((c) => board.querySelector(`[data-key="${c}"]`).classList.add('lit'));
    told.innerHTML = `<b>${t}</b> <span>${k}</span>`;
  };
  board.addEventListener('click', (e) => { const b = e.target.closest('[data-key]'); if (b) press(b.dataset.key); });
  board.addEventListener('pointerover', (e) => { const b = e.target.closest('[data-key]'); if (b && e.pointerType === 'mouse') press(b.dataset.key); });
  let boardSeen = false;
  new IntersectionObserver(([s]) => { boardSeen = s.isIntersecting; }, { threshold: 0.4 }).observe(board);
  // (The keys still do what they always do in a browser.)
  addEventListener('keydown', (e) => { if (boardSeen && !e.ctrlKey && !e.metaKey && !e.altKey && !e.target.closest('input')) press(e.code); });
  press('KeyT');

  // --- Pictures open up when you click them.
  const large = $('.large');
  document.querySelectorAll('.do img').forEach((i) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'open';
    b.setAttribute('aria-label', `Larger picture: ${i.alt}`);
    i.replaceWith(b);
    b.append(i);
    b.addEventListener('click', () => { large.firstElementChild.src = i.src; large.firstElementChild.alt = i.alt; large.showModal(); });
  });
  large.addEventListener('click', () => large.close());

  // --- Moving as you scroll.
  const hero = $('.hero'), sky = document.querySelectorAll('.hero > img, .hero > video'), bar = $('.along');
  const links = [...document.querySelectorAll('.top nav a')], parts = links.map((a) => $(a.getAttribute('href')));
  let due = false;
  const scrolled = () => {
    due = false;
    const y = scrollY, all = document.documentElement.scrollHeight - innerHeight;
    $('.top').classList.toggle('down', y > hero.offsetHeight - 80);
    bar.style.transform = `scaleX(${all > 0 ? Math.min(1, y / all) : 0})`;
    if (!still.matches && y < hero.offsetHeight) sky.forEach((s) => { s.style.transform = `translateY(${y * 0.28}px)`; });
    let on = -1;
    parts.forEach((p, i) => { if (p.getBoundingClientRect().top < innerHeight * 0.4) on = i; });
    links.forEach((a, i) => { if (i === on) a.setAttribute('aria-current', 'true'); else a.removeAttribute('aria-current'); });
  };
  addEventListener('scroll', () => { if (!due) { due = true; requestAnimationFrame(scrolled); } }, { passive: true });
  scrolled();
  if (!still.matches) {
    const seen = new IntersectionObserver((list) => list.forEach((s) => { if (s.isIntersecting) { s.target.classList.remove('wait'); seen.unobserve(s.target); } }));
    document.querySelectorAll('.do figure, .news li, .head').forEach((e) => { if (e.getBoundingClientRect().top > innerHeight) { e.classList.add('wait'); seen.observe(e); } });
  }

  // What's on the releases page now: build.json is the only thing to change for a new build.
  fetch('build.json').then((r) => r.json()).then((b) => {
    document.querySelectorAll('[data-build]').forEach((e) => { e.textContent = `${b.name}, ${b.date}. ${b.size}`; });
    $('[data-sum]').textContent = b.sha256;
    if (b.news) $('[data-news]').textContent = b.news;
  }).catch(() => {});
}
