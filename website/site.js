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
  const SIDES = [
    ['The Garrison', 'garrison', 'What stayed of the army when the orders stopped. They call it keeping the peace.'],
    ['The Red Tide', 'tide', 'Raiders out of the foundries. They take trucks first.'],
    ['The Chapter of Orrin', 'chapter', 'They keep the bells ringing, and everybody else outside the wall.'],
    ['The Harbour Union', 'union', 'Dockers, crane crews and fishing families. The port still works because they do.'],
    ['The Fenfolk', 'fen', 'Eel catchers and reed cutters. They trade fair and say little.'],
    ['The Wellkeepers', 'wells', 'Nurses and gardeners with the last clean beds.'],
    ['The Varnholt Linemen', 'lines', "Engineers from the power works. They'll climb anything."],
    ['Yours', 'yours', 'Eight emblems, eight colours, and whatever name you like.'],
  ];
  const KEYS = [['WASD', 'Move'], ['Shift, Space', 'Sprint, jump or climb'], ['C, V', 'Crouch, lie down'], ['Caps Lock', 'Walk quietly'], ['Q, E', 'Lean'], ['Mouse', 'Fire or swing, aim'], ['R, B', 'Reload, fire mode'], ['T, Y', 'Check magazine, chamber'], ['1, 2, 3', 'Guns'], ['4 to 8', 'Whatever you put there'], ['9, 0, H', 'Hatchet, pickaxe, holster'], ['F', 'Use, search, talk, drive'], ['Tab', 'Inventory and crafting'], ['G', 'Build'], ['J, M, K', 'Tasks, map, workbench'], ['N', 'Drop your backpack'], ['F5, F9', 'Save, load'], ['Esc', 'Pause and settings']];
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
  tabs.addEventListener('click', (e) => { const i = [...tabs.children].indexOf(e.target); if (i >= 0) show(i); });
  tabs.addEventListener('keydown', (e) => {
    const by = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (!by) return;
    const i = ([...tabs.children].indexOf(document.activeElement) + by + CITIES.length) % CITIES.length;
    show(i);
    tabs.children[i].focus();
  });
  show(3);
  $('.flags').innerHTML = SIDES.map(([n, f, t]) => `<li><img src="shots/flag-${f}.png" alt="" loading="lazy"><h3>${n}</h3><p>${t}</p></li>`).join('');
  $('.keys dl').innerHTML = KEYS.map(([k, t]) => `<div><dt>${k}</dt><dd>${t}</dd></div>`).join('');
  // What's on the releases page now: build.json is the only thing to change for a new build.
  fetch('build.json').then((r) => r.json()).then((b) => {
    document.querySelectorAll('[data-build]').forEach((e) => { e.textContent = `${b.name}, ${b.date}. ${b.size}`; });
    $('[data-sum]').textContent = b.sha256;
    if (b.news) $('[data-news]').textContent = b.news;
  }).catch(() => {});
}
