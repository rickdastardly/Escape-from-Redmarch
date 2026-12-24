// The flags: the same marks and colours the game draws (src/factions.rs), on cloth that moves.
{
  const COLOURS = [['Pine', 0.10, 0.30, 0.17], ['Midnight', 0.09, 0.11, 0.24], ['Oxblood', 0.36, 0.05, 0.08], ['Ochre', 0.72, 0.47, 0.09], ['Slate', 0.22, 0.27, 0.31], ['Plum', 0.29, 0.10, 0.31], ['Ice', 0.52, 0.68, 0.76], ['Black', 0.035, 0.035, 0.04]];
  const EMBLEMS = [['Pine', 0], ['Wolf', 8], ['Peaks', 9], ['Hammer', 10], ['Flame', 11], ['Stag', 12], ['Arrows', 13], ['Crown', 14]];
  // [name, mark, colour, about, home, how they take you at the start, who they fight]
  const SIDES = [
    ['The Garrison', 1, [0.30, 0.35, 0.20], 'What stayed of the army when the orders stopped. They call it keeping the peace.', 'Fort Aldous', 'They shoot on sight', [1, 2]],
    ['The Red Tide', 2, [0.62, 0.09, 0.07], 'Raiders out of the foundries. They paint what they take red, and they take trucks first.', 'Cinderbrook', 'They shoot on sight', [0, 2, 3, 5, 6]],
    ['The Chapter of Orrin', 3, [0.80, 0.77, 0.66], 'They keep the bells ringing, and everybody else outside the wall.', 'Saint Orrin', 'They shoot on sight', [0, 1, 4, 6]],
    ['The Harbour Union', 4, [0.08, 0.24, 0.42], 'Dockers, crane crews and fishing families. The port still works because they do.', 'Port Merrow', 'They let you pass', [1]],
    ['The Fenfolk', 5, [0.44, 0.38, 0.14], 'Eel catchers and reed cutters who know which ground holds. They trade fair and say little.', 'Sallowmere', 'They let you pass', [2]],
    ['The Wellkeepers', 6, [0.12, 0.46, 0.44], 'Nurses and gardeners with the last clean water, and the last clean beds.', 'Queenswell', 'They let you pass', [1]],
    ['The Varnholt Linemen', 7, [0.88, 0.52, 0.08], "Engineers from the power works. They want the lights back on, and they'll climb anything.", 'Varnholt', 'They let you pass', [1, 2]],
  ];

  // --- The marks. x and y go from -1 to 1, y up.
  const { abs, hypot, sin, cos, PI, min, max } = Math;
  const inside = (poly, x, y) => {
    let odd = false;
    for (let i = 0; i < poly.length; i++) {
      const [ax, ay] = poly[i], [bx, by] = poly[(i + 1) % poly.length];
      if ((ay > y) !== (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax) odd = !odd;
    }
    return odd;
  };
  const off = (ax, ay, bx, by, x, y) => {
    const dx = bx - ax, dy = by - ay, t = max(0, min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)));
    return hypot(x - ax - dx * t, y - ay - dy * t);
  };
  const mod = (a, b) => ((a % b) + b) % b;
  const drawn = (k, x, y) => {
    const m = abs(x);
    const line = (ax, ay, bx, by, w) => off(ax, ay, bx, by, x, y) < w;
    const ring = (cx, cy, r, w) => abs(hypot(x - cx, y - cy) - r) < w;
    const dot = (cx, cy, r) => hypot(x - cx, y - cy) < r;
    const mirror = (p) => inside(p, m, y);
    switch (k) {
      case 0: return mirror([[-0.01, 0.92], [0.34, 0.42], [0.18, 0.42], [0.5, 0.02], [0.28, 0.02], [0.68, -0.52], [0.09, -0.52], [0.09, -0.86], [-0.01, -0.86]]);
      case 1: {
        const a = abs(mod(Math.atan2(x, y), PI * 0.4) - PI / 5);
        return hypot(x, y) < 0.60 / max(0.2, 1 + (PI / 5 - a) * 2.3) || ring(0, 0, 0.82, 0.07);
      }
      case 2: return m < 0.86 && [0.42, -0.08, -0.58].some((h) => abs(y - h - 0.15 * (abs(sin(x * 4.4 + h * 3)) ** 0.7 * 2 - 1)) < 0.095);
      case 3: return mirror([[-0.01, 0.42], [0.2, 0.36], [0.3, 0.12], [0.36, -0.28], [0.6, -0.52], [-0.01, -0.52]]) || dot(0, -0.66, 0.12) || line(0, 0.42, 0, 0.94, 0.055) || line(-0.2, 0.74, 0.2, 0.74, 0.055);
      case 4: return ring(0, 0.7, 0.14, 0.055) || line(0, 0.54, 0, -0.76, 0.07) || line(-0.32, 0.34, 0.32, 0.34, 0.06) || (ring(0, -0.18, 0.6, 0.075) && y < -0.3) || mirror([[0.44, -0.34], [0.78, -0.34], [0.66, -0.04]]);
      case 5: return line(-0.05, -0.8, -0.05, -0.2, 0.035) || line(0.1, -0.8, 0.1, -0.2, 0.035) || hypot((x - 0.06) / 0.4, (y + 0.02) / 0.22) < 1 || line(-0.24, 0.08, -0.34, 0.42, 0.065) || line(-0.34, 0.42, -0.2, 0.68, 0.06) || inside([[-0.26, 0.78], [-0.1, 0.72], [-0.16, 0.6], [-0.78, 0.6]], x, y) || line(0.62, -0.84, 0.68, 0.5, 0.032) || line(0.68, 0.34, 0.69, 0.66, 0.075) || line(0.8, -0.84, 0.86, 0.16, 0.032) || line(0.86, 0.02, 0.87, 0.32, 0.075);
      case 6: {
        const drop = y > -0.1 ? m < 0.56 * max(0, 0.9 - y) ** 1.25 : dot(0, -0.22, 0.565);
        return drop && (!(dot(-0.26, -0.24, 0.42) && dot(0.26, -0.24, 0.42)) || line(0, -0.55, 0, 0.02, 0.03));
      }
      case 7: return inside([[0.16, 0.9], [-0.44, -0.06], [-0.04, -0.06], [-0.2, -0.9], [0.44, 0.14], [0.04, 0.14]], x, y) || (m > 0.5 && m < 0.94 && [0.34, 0, -0.34].some((h) => abs(y - h + 0.4 * (m - 0.75) ** 2) < 0.045));
      case 8: return mirror([[-0.01, 0.36], [0.2, 0.42], [0.5, 0.92], [0.62, 0.3], [0.84, -0.06], [0.52, -0.16], [0.42, -0.36], [0.2, -0.5], [0.13, -0.86], [-0.01, -0.9]]) && !mirror([[0.16, 0], [0.46, 0.17], [0.38, -0.02]]) && !mirror([[-0.01, -0.62], [0.09, -0.62], [0.05, -0.74], [-0.01, -0.77]]);
      case 9: return (inside([[-0.94, -0.62], [-0.2, 0.72], [0.56, -0.62]], x, y) || inside([[0.1, -0.62], [0.52, 0.24], [0.96, -0.62]], x, y)) && !inside([[-0.52, 0.12], [-0.36, 0], [-0.22, 0.14], [-0.06, -0.02], [0.12, 0.13], [0.12, 0.06], [-0.06, -0.1], [-0.22, 0.05], [-0.36, -0.1], [-0.56, 0.04]], x, y);
      case 10: {
        const c = Math.SQRT1_2, qx = (x + y) * c, qy = (y - x) * c, rx = (y - x) * c, ry = (x + y) * c;
        return (abs(qy) < 0.075 && abs(qx) < 0.88) || (qx >= 0.52 && qx < 0.86 && abs(qy) < 0.33) || (abs(ry) < 0.08 && abs(rx) < 0.68) || (hypot(rx - 0.74, ry) < 0.24 && !(rx > 0.72 && abs(ry) < 0.1)) || abs(hypot(rx + 0.74, ry) - 0.13) < 0.075;
      }
      case 11: return inside([[0.02, 0.95], [0.3, 0.5], [0.28, 0.24], [0.42, 0.38], [0.6, -0.06], [0.56, -0.5], [0.3, -0.84], [-0.3, -0.84], [-0.58, -0.48], [-0.56, -0.04], [-0.36, 0.3], [-0.26, 0.06], [-0.16, 0.5]], x, y) && !inside([[0.04, 0.12], [0.22, -0.22], [0.24, -0.54], [0.1, -0.72], [-0.12, -0.72], [-0.26, -0.5], [-0.16, -0.24], [-0.08, -0.34]], x, y);
      case 12: return mirror([[-0.01, -0.02], [0.14, 0.02], [0.38, 0.1], [0.2, -0.14], [0.17, -0.42], [0.09, -0.84], [-0.01, -0.88]]) || [[0.1, 0, 0.24, 0.36], [0.24, 0.36, 0.58, 0.5], [0.58, 0.5, 0.66, 0.9], [0.42, 0.44, 0.4, 0.82], [0.2, 0.26, 0.12, 0.62], [0.6, 0.6, 0.84, 0.72]].some((l) => off(...l, m, y) < 0.05);
      case 13: return [-0.62, 0, 0.62].some((a) => {
        const v = y + 0.12, qx = x * cos(a) + v * sin(a), qy = v * cos(a) - x * sin(a);
        return (abs(qx) < 0.045 && abs(qy) < 0.74) || inside([[-0.14, 0.62], [0, 0.98], [0.14, 0.62]], qx, qy) || (qy < -0.5 && qy > -0.82 && abs(qx) < 0.13 && mod(abs(qx) + qy * 6, 0.6) < 0.36);
      }) || (m < 0.26 && abs(y + 0.12) < 0.075);
      default: return mirror([[-0.01, 0.62], [0.2, 0.02], [0.56, 0.42], [0.68, -0.46], [-0.01, -0.46]]) || hypot(m, y - 0.7) < 0.1 || hypot(m - 0.6, y - 0.5) < 0.1 || (m < 0.68 && y >= -0.7 && y < -0.55);
    }
  };

  // --- A flag laid flat: the colour, a paler mark (or a darker one, on a pale flag), and a hem.
  const WIDE = 300, done = new Map();
  const flat = (k, rgb, W = WIDE) => {
    const key = `${k} ${rgb} ${W}`, H = W * 2 / 3;
    if (done.has(key)) return done.get(key);
    const c = document.createElement('canvas');
    c.width = W; c.height = H;
    const g = c.getContext('2d'), px = g.createImageData(W, H), d = px.data;
    const ink = rgb[0] * 0.3 + rgb[1] * 0.59 + rgb[2] * 0.11 > 0.5 ? [0.10, 0.09, 0.10] : [0.90, 0.87, 0.78];
    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W; x++) {
        let n = 0;
        for (const [sx, sy] of [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]]) {
          const u = (x + sx - W / 2) / (H * 0.41), v = (H / 2 - y - sy) / (H * 0.41);
          if (abs(u) < 1 && abs(v) < 1 && drawn(k, u, v)) n++;
        }
        const hem = min(x, y, W - 1 - x, H - 1 - y) === Math.round(W / 60) ? 0.72 : x < W / 27 ? 0.82 : 1;
        for (let i = 0; i < 3; i++) d[(y * W + x) * 4 + i] = (rgb[i] + (ink[i] - rgb[i]) * n / 4) * hem * 255;
        d[(y * W + x) * 4 + 3] = 255;
      }
    }
    g.putImageData(px, 0, 0);
    done.set(key, c);
    return c;
  };

  // --- The same flag in the wind, a strip at a time.
  const fly = (canvas, image, t) => {
    const g = canvas.getContext('2d'), w = canvas.width, h = canvas.height, step = max(2, Math.round(w / 240));
    g.clearRect(0, 0, w, h);
    for (let x = 0; x < w; x += step) {
      const u = x / w, loose = u ** 1.15;
      const a = u * 7.2 - t * 4.2, b = u * 12.5 - t * 6.6;
      const y = h * (0.09 + (sin(a) * 0.055 + sin(b) * 0.014 + 0.03 * u) * loose);
      g.drawImage(image, u * image.width, 0, step / w * image.width, image.height, x, y, step, h * 0.82);
      const slope = (cos(a) * 0.8 + cos(b) * 0.3) * loose;
      g.fillStyle = slope > 0 ? `rgba(0,0,0,${slope * 0.3})` : `rgba(255,255,255,${-slope * 0.13})`;
      g.fillRect(x, y, step, h * 0.82);
    }
  };

  const $ = (q) => document.querySelector(q);
  const still = matchMedia('(prefers-reduced-motion: reduce)');
  const flags = [];
  const add = (canvas, image) => { const f = { canvas, image, seen: false, late: flags.length * 1.7 }; flags.push(f); watch.observe(canvas); if (image) fly(canvas, image, f.late); return f; };
  let running = false;
  const tick = (ms) => {
    const on = flags.filter((f) => f.seen);
    on.forEach((f) => fly(f.canvas, f.image, still.matches ? 0.6 : ms / 1000 + f.late));
    running = on.length > 0 && !still.matches;
    if (running) requestAnimationFrame(tick);
  };
  const wake = () => { if (!running) { running = true; requestAnimationFrame(tick); } };
  const watch = new IntersectionObserver((seen) => {
    seen.forEach((s) => { flags.find((f) => f.canvas === s.target).seen = s.isIntersecting; });
    wake();
  });

  // Pick one, and the page flies its colours.
  const box = $('.flags'), part = $('.factions'), about = $('.about');
  box.innerHTML = SIDES.map(([n]) => `<button type="button"><canvas width="360" height="256" aria-hidden="true"></canvas><b>${n}</b></button>`).join('');
  box.querySelectorAll('canvas').forEach((c, i) => add(c, flat(SIDES[i][1], SIDES[i][2])));
  const meet = (i) => {
    const [n, , rgb, text, home, mood, foes] = SIDES[i];
    const pale = rgb[0] * 0.3 + rgb[1] * 0.59 + rgb[2] * 0.11 > 0.45;
    part.style.setProperty('--field', `rgb(${rgb.map((v) => Math.round(v * 255 * (pale ? 1 : 0.86)))})`);
    part.style.setProperty('--on', pale ? '#1a1912' : '#f2ecda');
    [...box.children].forEach((b, k) => b.setAttribute('aria-pressed', k === i));
    about.querySelector('h3').textContent = n;
    about.querySelector('p').textContent = text;
    $('[data-home]').textContent = home;
    $('[data-mood]').textContent = mood;
    $('[data-foes]').textContent = foes.map((f) => SIDES[f][0]).join(', ');
  };
  box.addEventListener('click', (e) => { const i = [...box.children].indexOf(e.target.closest('button')); if (i >= 0) meet(i); });
  meet(1);

  // --- Yours.
  const mine = { emblem: 1, colour: 1, name: '' };
  const big = add($('.maker canvas'), null);
  const marks = $('[data-marks]'), paints = $('[data-paints]'), name = $('#flag-name');
  const css = ([, r, g, b]) => `rgb(${[r, g, b].map((v) => Math.round(v * 255))})`;
  marks.innerHTML = EMBLEMS.map(([n]) => `<button type="button" aria-label="${n}" title="${n}"><canvas width="${WIDE}" height="${WIDE * 2 / 3}"></canvas></button>`).join('');
  paints.innerHTML = COLOURS.map((c) => `<button type="button" aria-label="${c[0]}" title="${c[0]}" style="background:${css(c)}"></button>`).join('');
  const change = () => {
    const rgb = COLOURS[mine.colour].slice(1);
    big.image = flat(EMBLEMS[mine.emblem][1], rgb, 720);
    if (!big.seen) fly(big.canvas, big.image, 0.6);
    [...marks.children].forEach((b, i) => { b.setAttribute('aria-pressed', i === mine.emblem); b.firstChild.getContext('2d').drawImage(flat(EMBLEMS[i][1], rgb), 0, 0); });
    [...paints.children].forEach((b, i) => b.setAttribute('aria-pressed', i === mine.colour));
    $('[data-flag-name]').textContent = mine.name.trim() || 'Your people';
    wake();
    document.dispatchEvent(new CustomEvent('banner', { detail: { image: big.image, name: mine.name.trim() || 'Your people' } }));
  };
  const pick = (box, what) => box.addEventListener('click', (e) => {
    const i = [...box.children].indexOf(e.target.closest('button'));
    if (i >= 0) { mine[what] = i; change(); }
  });
  pick(marks, 'emblem');
  pick(paints, 'colour');
  name.addEventListener('input', () => { mine.name = name.value; change(); });
  $('[data-any]').addEventListener('click', () => {
    const other = (n, not) => (not + 1 + Math.floor(Math.random() * (n - 1))) % n;
    mine.emblem = other(EMBLEMS.length, mine.emblem);
    mine.colour = other(COLOURS.length, mine.colour);
    change();
  });
  change();
}
