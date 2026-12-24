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
  const tabs = $('.places'), img = $('.place img');
  const show = (i) => {
    const [name, file, text] = CITIES[i];
    img.src = `shots/${file}.jpg`;
    img.alt = `${name}, in the game`;
    $('.place h3').textContent = name;
    $('.place p').textContent = text;
    [...tabs.children].forEach((b, k) => { b.setAttribute('aria-selected', k === i); b.tabIndex = k === i ? 0 : -1; });
  };
  tabs.innerHTML = CITIES.map(([n, f]) => `<button role="tab" id="city-${f}">${n}</button>`).join('');
  tabs.addEventListener('click', (e) => { const i = [...tabs.children].indexOf(e.target); if (i >= 0) pick(i); });
  tabs.addEventListener('keydown', (e) => {
    const by = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (!by) return;
    const i = ([...tabs.children].indexOf(document.activeElement) + by + CITIES.length) % CITIES.length;
    pick(i);
    tabs.children[i].focus();
  });
  const pick = (i) => { show(i); document.dispatchEvent(new CustomEvent('pick-city', { detail: CITIES[i][0] })); };
  document.addEventListener('city', (e) => show(CITIES.findIndex((c) => c[0] === e.detail)));
  show(3);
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
  const still = matchMedia('(prefers-reduced-motion: reduce)');
  const hero = $('.hero'), sky = $('.hero > img'), bar = $('.along');
  const links = [...document.querySelectorAll('.top nav a')], parts = links.map((a) => $(a.getAttribute('href')));
  let due = false;
  const scrolled = () => {
    due = false;
    const y = scrollY, all = document.documentElement.scrollHeight - innerHeight;
    bar.style.transform = `scaleX(${all > 0 ? Math.min(1, y / all) : 0})`;
    if (!still.matches && y < hero.offsetHeight) sky.style.transform = `translateY(${y * 0.28}px) scale(${1.04 + y * 0.00012})`;
    let on = -1;
    parts.forEach((p, i) => { if (p.getBoundingClientRect().top < innerHeight * 0.4) on = i; });
    links.forEach((a, i) => { if (i === on) a.setAttribute('aria-current', 'true'); else a.removeAttribute('aria-current'); });
  };
  addEventListener('scroll', () => { if (!due) { due = true; requestAnimationFrame(scrolled); } }, { passive: true });
  scrolled();
  if (!still.matches) {
    const seen = new IntersectionObserver((list) => list.forEach((s) => { if (s.isIntersecting) { s.target.classList.remove('wait'); seen.unobserve(s.target); } }));
    document.querySelectorAll('.do figure, .news li').forEach((e) => { if (e.getBoundingClientRect().top > innerHeight) { e.classList.add('wait'); seen.observe(e); } });
  }

  // What's on the releases page now: build.json is the only thing to change for a new build.
  fetch('build.json').then((r) => r.json()).then((b) => {
    document.querySelectorAll('[data-build]').forEach((e) => { e.textContent = `${b.name}, ${b.date}. ${b.size}`; });
    $('[data-sum]').textContent = b.sha256;
    if (b.news) $('[data-news]').textContent = b.news;
  }).catch(() => {});
}
