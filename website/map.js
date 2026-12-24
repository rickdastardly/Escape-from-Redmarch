// The map: drawn from map.json, which the game writes out itself (web_map in src/region.rs).
{
  const $ = (q) => document.querySelector(q);
  const box = $('.chart'), canvas = $('.chart canvas'), g = canvas.getContext('2d');
  const still = matchMedia('(prefers-reduced-motion: reduce)');
  const HALF = 4050;
  const KINDS = {
    city: ['City', 'Shops, stairwells and rooftops, and somebody already in charge.'],
    town: ['Town', 'A few streets, a few shops, and fewer friends.'],
    village: ['Village', 'A lane of houses. Quiet, mostly.'],
    farm: ['Farm', 'A house, two barns and a yard.'],
    station: ['Fuel station', 'Fuel for the truck, if nobody has drained the pumps.'],
    sawmill: ['Sawmill', 'Stacked logs and tools.'],
    depot: ['Depot', "Army stores. The Garrison counts them as theirs."],
    church: ['Church', 'Thick walls and a view from the yard.'],
    camp: ['Scav camp', 'Tents, a fire, and people who shoot first.'],
    claim: ['Good ground for a base', ''],
  };
  const SHOW = [['claim', 'Places to settle'], ['town village', 'Towns and villages'], ['farm station sawmill depot church', 'Farms, fuel and stores'], ['camp', 'Scav camps']];
  const shown = new Set(['city', 'claim', 'town', 'village']);

  // The country as the game paints it, 8192 metres across.
  const land = new Image();
  land.onload = () => draw();
  land.src = 'shots/map.jpg';

  let map, view = { x: 0, z: 0, zoom: 1 }, size = 600, dots = 1;
  let chosen = null, over = null, route = null, flag = null, home = null, queued = false;
  const scale = () => size / (HALF * 2) * view.zoom;
  const sx = (x) => (x - view.x) * scale() + size / 2, sy = (z) => (z - view.z) * scale() + size / 2;
  const back = (px, py) => [(px - size / 2) / scale() + view.x, (py - size / 2) / scale() + view.z];
  const hold = () => {
    view.zoom = Math.max(1, Math.min(14, view.zoom));
    const room = HALF - HALF / view.zoom;
    view.x = Math.max(-room, Math.min(room, view.x));
    view.z = Math.max(-room, Math.min(room, view.z));
    canvas.style.touchAction = view.zoom > 1.01 ? 'none' : 'pan-y';
  };
  const draw = () => { if (!queued) { queued = true; requestAnimationFrame(paint); } };

  // --- Drawing it.
  const trace = (p, from = 0, to = p.length) => { for (let i = from; i < to; i += 2) g[i === from ? 'moveTo' : 'lineTo'](sx(p[i]), sy(p[i + 1])); };
  const word = (text, x, y, font, colour, side = 'center') => {
    g.font = font; g.textAlign = side; g.textBaseline = 'middle';
    g.lineWidth = 5; g.lineJoin = 'round'; g.strokeStyle = '#14180f'; g.strokeText(text, x, y);
    g.fillStyle = colour; g.fillText(text, x, y);
  };
  const mark = (p, r) => {
    const x = sx(p.x), y = sy(p.z);
    if (p.kind === 'claim') {
      g.strokeStyle = g.fillStyle = '#f2ecda'; g.lineWidth = 1.6;
      g.beginPath(); g.moveTo(x, y); g.lineTo(x, y - r * 2.6); g.stroke();
      g.beginPath(); g.moveTo(x, y - r * 2.6); g.lineTo(x + r * 1.9, y - r * 1.9); g.lineTo(x, y - r * 1.2); g.fill();
      return;
    }
    g.fillStyle = p.kind === 'camp' ? '#d9563f' : p.kind === 'station' ? '#e0a63c' : '#c3bfa9';
    g.beginPath();
    if (p.kind === 'camp') { g.moveTo(x, y - r); g.lineTo(x + r, y + r * 0.8); g.lineTo(x - r, y + r * 0.8); } else g.arc(x, y, r * 0.8, 0, 7);
    g.fill();
  };
  function paint() {
    queued = false;
    if (!map) return;
    const k = scale();
    g.setTransform(dots, 0, 0, dots, 0, 0);
    g.fillStyle = '#4a4d38'; g.fillRect(0, 0, size, size);
    if (land.complete && land.naturalWidth) g.drawImage(land, sx(-4096), sy(-4096), 8192 * k, 8192 * k);
    // Water.
    g.fillStyle = '#27435a'; g.strokeStyle = '#8fb0b5'; g.lineWidth = 1;
    map.lakes.forEach(([, p]) => { g.beginPath(); trace(p); g.closePath(); g.fill(); g.stroke(); });
    // Roads: tracks, lanes, then tarmac.
    [['#8d8768', 3], ['#a59f80', 4.2], ['#cfc8ab', 6.4]].forEach(([c, w], way) => {
      if (way === 0 && view.zoom < 2) return;
      g.strokeStyle = c; g.lineWidth = Math.max([0.7, 0.9, 1.3][way], w * k); g.lineJoin = 'round';
      g.beginPath();
      map.roads.forEach(([is, p]) => { if (is === way) trace(p); });
      g.stroke();
    });
    // Every building.
    const h = map.houses;
    g.fillStyle = '#efe6cb';
    g.beginPath();
    for (let i = 0; i < h.length; i += 5) {
      const x = sx(h[i]), y = sy(h[i + 1]);
      if (x < -20 || y < -20 || x > size + 20 || y > size + 20) continue;
      const a = h[i + 4] * Math.PI / 180, c = Math.cos(a) * k, s = Math.sin(a) * k, u = Math.max(h[i + 2], 0.45 / k), v = Math.max(h[i + 3], 0.45 / k);
      g.moveTo(x - u * c + v * s, y - u * s - v * c);
      g.lineTo(x + u * c + v * s, y + u * s - v * c);
      g.lineTo(x + u * c - v * s, y + u * s + v * c);
      g.lineTo(x - u * c - v * s, y - u * s + v * c);
      g.closePath();
    }
    g.fill();
    // The way there, and the truck on it.
    if (route) {
      const last = Math.max(2, Math.floor(route.done) * 2 + 2);
      g.strokeStyle = '#ff5a3c'; g.lineWidth = 4; g.lineCap = 'round';
      g.beginPath(); trace(route.points, 0, Math.min(last, route.points.length));
      const [x, z] = spot(route.done);
      g.lineTo(sx(x), sy(z)); g.stroke();
      const [x2, z2] = spot(Math.min(route.done + 0.6, route.points.length / 2 - 1));
      if (x2 !== x || z2 !== z) route.turn = Math.atan2(z2 - z, x2 - x);
      g.save(); g.translate(sx(x), sy(z)); g.rotate(route.turn || 0);
      g.fillStyle = '#1b2017'; g.fillRect(-11, -6.5, 22, 13);
      g.fillStyle = '#f2ecda'; g.fillRect(-9, -4.5, 9, 9); g.fillStyle = '#e0a63c'; g.fillRect(2, -4.5, 7, 9);
      g.restore();
    }
    // Marks and names, the big ones first, and nothing on top of anything else.
    const taken = [], small = size < 460;
    const free = (x, y, w, t) => {
      if (taken.some((b) => Math.abs(b[0] - x) < b[2] + w && Math.abs(b[1] - y) < b[3] + t)) return false;
      taken.push([x, y, w, t]);
      return true;
    };
    const near = (p) => p === chosen || p === over;
    const r = Math.min(6, 3 + view.zoom * 0.5);
    map.places.filter((p) => p.kind !== 'city' && p !== home && (shown.has(p.kind) || near(p))).forEach((p) => {
      if (p.kind !== 'town' && p.kind !== 'village') mark(p, near(p) ? r * 1.6 : r);
    });
    const shelter = [sx(0), sy(0)];
    g.fillStyle = '#a8321f'; g.strokeStyle = '#f2ecda'; g.lineWidth = 2;
    g.beginPath(); g.arc(...shelter, 5, 0, 7); g.fill(); g.stroke();
    const list = [...map.places].sort((a, b) => near(b) - near(a) || rank(a) - rank(b));
    list.forEach((p) => {
      if (p === home || (!shown.has(p.kind) && !near(p))) return;
      const big = p.kind === 'city', town = p.kind === 'town';
      if (!near(p) && !big && view.zoom < (town ? 1.7 : p.kind === 'village' ? 2.6 : 3.4)) return;
      const f = big ? (small ? 17 : 22) : town ? 17 : 15;
      const font = `600 ${f}px "Barlow Condensed", sans-serif`;
      g.font = font;
      const beside = !big && !town && p.kind !== 'village';
      const half = g.measureText(p.name).width / 2;
      // (Kept on the map at its edges.)
      const x = Math.max(half + 4, Math.min(size - half - 4, sx(p.x) + (beside ? half + 14 : 0))), y = sy(p.z) - (big ? Math.max(22, 330 * k) : beside ? 4 : 13);
      if (sx(p.x) < -9 || sx(p.x) > size + 9 || y < 0 || y > size) return;
      if (free(x, y, half + 3, f * 0.55) || near(p)) word(p.name, x, y, font, near(p) ? '#ffb7a6' : big || town ? '#f2ecda' : '#d6cdb2');
    });
    if (free(shelter[0], shelter[1] + 16, 40, 8)) word('Your shelter', shelter[0], shelter[1] + 16, '600 15px "Barlow Condensed", sans-serif', '#ffb7a6');
    if (home && flag) {
      const x = sx(home.x), y = sy(home.z), w = Math.max(34, Math.min(60, size / 12));
      g.fillStyle = '#f2ecda'; g.fillRect(x - 1, y - w * 1.3, 2.5, w * 1.3);
      const now = performance.now(), up = still.matches ? 1 : Math.min(1, (now - raised) / 1200), f = flag.image, n = 16;
      for (let i = 0; i < n; i++) g.drawImage(f, f.width * i / n, 0, f.width / n, f.height, x + 1.5 + w * i / n, y - w * 0.66 - w * 0.64 * up + (still.matches ? 0 : Math.sin(i * 0.45 - now / 190) * i * 0.16), w / n + 0.6, w * 2 / 3);
      word(flag.name, x + 2, y + 11, '600 16px "Barlow Condensed", sans-serif', '#f2ecda');
    }
    const metres = [2000, 1000, 500, 200, 100, 50].find((m) => m * k < size * 0.3) || 50;
    g.fillStyle = '#f2ecda'; g.fillRect(14, size - 16, metres * k, 3);
    word(metres >= 1000 ? `${metres / 1000} km` : `${metres} m`, 14, size - 28, '600 15px "Barlow Condensed", sans-serif', '#f2ecda', 'left');
  }
  const rank = (p) => ['city', 'town', 'claim', 'village'].indexOf(p.kind) >>> 0;

  // --- Getting about it.
  let going = 0;
  const go = (to) => {
    const from = { ...view }, start = performance.now(), me = ++going;
    if (still.matches) { Object.assign(view, to); hold(); draw(); return; }
    const step = (now) => {
      if (me !== going) return;
      const t = Math.min(1, Math.max(0, (now - start) / 700)), e = t * t * (3 - 2 * t);
      view = { x: from.x + (to.x - from.x) * e, z: from.z + (to.z - from.z) * e, zoom: from.zoom * (to.zoom / from.zoom) ** e };
      hold(); draw();
      if (t < 1) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  };
  const zoom = (by, px = size / 2, py = size / 2) => {
    going++;
    const [x, z] = back(px, py);
    view.zoom = Math.max(1, Math.min(14, view.zoom * by));
    view.x = x - (px - size / 2) / scale();
    view.z = z - (py - size / 2) / scale();
    hold(); draw();
  };
  const find = (px, py, reach) => {
    let best = null, d = reach;
    map.places.forEach((p) => {
      if (!shown.has(p.kind)) return;
      const far = Math.hypot(sx(p.x) - px, sy(p.z) - py) - (p.kind === 'city' ? 330 * scale() : 0);
      if (far < d) { d = far; best = p; }
    });
    return best;
  };

  // --- What's there.
  const say = (m) => (m < 950 ? `${Math.round(m / 50) * 50} m` : `${(m / 1000).toFixed(1)} km`);
  const which = (p) => ['east', 'south-east', 'south', 'south-west', 'west', 'north-west', 'north', 'north-east'][Math.round(Math.atan2(p.z, p.x) / (Math.PI / 4) + 8) % 8];
  const choose = (p, closer = true) => {
    chosen = p; route = null;
    const [kind, about] = KINDS[p.kind];
    $('[data-kind]').textContent = kind;
    $('[data-place]').textContent = p.name;
    $('[data-about]').textContent = p.about || about;
    $('[data-where]').textContent = `${say(Math.hypot(p.x, p.z))} ${which(p)} of your shelter`;
    $('[data-settle]').hidden = p.kind !== 'claim';
    $('[data-drive]').hidden = false;
    if (p.kind === 'city') document.dispatchEvent(new CustomEvent('city', { detail: p.name }));
    if (closer) go({ x: p.x, z: p.z, zoom: Math.max(view.zoom, p.kind === 'city' ? 5 : 6) });
    draw();
  };

  // --- The way there by road. Every bend is a place to turn.
  let net;
  const roads = () => {
    const at = [], ways = [], ends = [], road = [], cells = new Map(), key = (x, z) => `${Math.floor(x / 60)},${Math.floor(z / 60)}`;
    const join = (a, b, cost) => { ways[a].push([b, cost]); ways[b].push([a, cost]); };
    map.roads.forEach(([way, p], r) => {
      const first = at.length, last = first + p.length / 2 - 1;
      ends.push([first, first, last], [last, first, last]);
      for (let i = 0; i < p.length; i += 2) {
        const n = at.push([p[i], p[i + 1]]) - 1;
        ways.push([]);
        road.push(r);
        if (i) join(n - 1, n, Math.hypot(p[i] - p[i - 2], p[i + 1] - p[i - 1]) * [2, 1.4, 1][way]);
        const c = key(p[i], p[i + 1]);
        if (!cells.has(c)) cells.set(c, []);
        cells.get(c).push(n);
      }
    });
    // Where a road stops, it carries on with whatever other roads are near.
    ends.forEach(([n, from, to]) => {
      const [x, z] = at[n], best = new Map();
      for (let i = -120; i <= 120; i += 60) for (let j = -120; j <= 120; j += 60) (cells.get(key(x + i, z + j)) || []).forEach((m) => {
        const d = Math.hypot(at[m][0] - x, at[m][1] - z);
        if ((m < from || m > to) && d < 135 && d < (best.get(road[m]) || [Infinity])[0]) best.set(road[m], [d, m]);
      });
      best.forEach(([d, m]) => join(n, m, d * 1.5 + 1));
    });
    // Not every street in a town is on the map, so there's always a way through the middle.
    map.places.filter((p) => p.kind === 'town' || p.kind === 'city').forEach((p) => {
      const near = new Map(), reach = p.kind === 'town' ? 190 : 520;
      road.forEach((r, n) => {
        const d = Math.hypot(at[n][0] - p.x, at[n][1] - p.z);
        if (d < (near.get(r) || [reach])[0]) near.set(r, [d, n]);
      });
      const mid = at.push([p.x, p.z]) - 1;
      ways.push([]);
      near.forEach(([d, n]) => join(mid, n, d * 2));
    });
    return { at, ways };
  };
  const nearest = (x, z) => net.at.reduce((b, q, n) => { const d = Math.hypot(q[0] - x, q[1] - z); return d < b[0] ? [d, n] : b; }, [Infinity, 0])[1];
  const way = (p) => {
    net = net || roads();
    const from = nearest(0, 60), to = nearest(p.x, p.z), cost = new Float64Array(net.at.length).fill(Infinity), came = new Int32Array(net.at.length).fill(-1);
    // A heap of [cost, place].
    const heap = [[0, from]];
    cost[from] = 0;
    while (heap.length) {
      const [c, n] = heap[0], last = heap.pop();
      if (heap.length) {
        let i = 0;
        for (;;) {
          let j = i * 2 + 1;
          if (j + 1 < heap.length && heap[j + 1][0] < heap[j][0]) j++;
          if (j >= heap.length || heap[j][0] >= last[0]) break;
          heap[i] = heap[j]; i = j;
        }
        heap[i] = last;
      }
      if (n === to) break;
      if (c > cost[n]) continue;
      net.ways[n].forEach(([m, d]) => {
        if (c + d >= cost[m]) return;
        cost[m] = c + d; came[m] = n;
        let i = heap.push([c + d, m]) - 1;
        while (i && heap[(i - 1) >> 1][0] > c + d) { heap[i] = heap[(i - 1) >> 1]; i = (i - 1) >> 1; }
        heap[i] = [c + d, m];
      });
    }
    if (cost[to] === Infinity) return [0, 0, p.x, p.z];
    const line = [p.x, p.z];
    for (let n = to; n >= 0; n = came[n]) line.unshift(...net.at[n]);
    return [0, 0, ...line];
  };
  const spot = (t) => {
    const p = route.points, i = Math.min(Math.floor(t), p.length / 2 - 2), f = t - i;
    return [p[i * 2] + (p[i * 2 + 2] - p[i * 2]) * f, p[i * 2 + 1] + (p[i * 2 + 3] - p[i * 2 + 1]) * f];
  };
  const drive = () => {
    const points = way(chosen), far = [0];
    for (let i = 2; i < points.length; i += 2) far.push(far[far.length - 1] + Math.hypot(points[i] - points[i - 2], points[i + 1] - points[i - 1]));
    const all = far[far.length - 1], end = far.length - 1, mine = { points, done: 0 };
    route = mine;
    $('[data-where]').textContent = `${say(all)} from your shelter by road`;
    const xs = points.filter((_, i) => i % 2 === 0), zs = points.filter((_, i) => i % 2);
    const [x0, x1, z0, z1] = [Math.min(...xs), Math.max(...xs), Math.min(...zs), Math.max(...zs)];
    go({ x: (x0 + x1) / 2, z: (z0 + z1) / 2, zoom: Math.min(6, HALF * 2 / (Math.max(x1 - x0, z1 - z0) + 900)) });
    if (still.matches) { route.done = end; draw(); return; }
    const start = performance.now() + 500, time = Math.min(9000, 2500 + all * 1.2);
    let i = 0;
    const step = (now) => {
      if (route !== mine) return;
      const d = all * Math.min(1, Math.max(0, (now - start) / time));
      while (i < end - 1 && far[i + 1] < d) i++;
      route.done = d >= all ? end : i + (d - far[i]) / (far[i + 1] - far[i] || 1);
      draw();
      if (d < all) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  };

  // --- Your flag going up, and moving in the wind for as long as you can see it.
  let raised = 0, seen = false, waving = false;
  const flutter = () => {
    if (waving || !home || !seen) return;
    waving = true;
    const step = () => { draw(); if (home && seen && !still.matches) requestAnimationFrame(step); else waving = false; };
    step();
  };
  new IntersectionObserver(([s]) => { seen = s.isIntersecting; flutter(); }).observe(canvas);

  // --- Hands on it.
  const fingers = new Map();
  let moved = 0, apart = 0;
  const here = (e) => { const b = canvas.getBoundingClientRect(); return [e.clientX - b.left, e.clientY - b.top]; };
  canvas.addEventListener('pointerdown', (e) => { fingers.set(e.pointerId, here(e)); if (fingers.size === 1) moved = 0; apart = 0; });
  canvas.addEventListener('pointermove', (e) => {
    if (!map) return;
    const p = here(e), was = fingers.get(e.pointerId);
    if (!was) {
      const o = find(...p, 16);
      if (o !== over) { over = o; canvas.style.cursor = o ? 'pointer' : 'grab'; draw(); }
      return;
    }
    fingers.set(e.pointerId, p);
    moved += Math.hypot(p[0] - was[0], p[1] - was[1]);
    if (fingers.size === 2) {
      const [a, b] = [...fingers.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1]);
      if (apart) zoom(d / apart, (a[0] + b[0]) / 2, (a[1] + b[1]) / 2);
      apart = d;
    } else if (moved > 5) {
      if (!canvas.hasPointerCapture(e.pointerId)) canvas.setPointerCapture(e.pointerId);
      going++;
      view.x -= (p[0] - was[0]) / scale(); view.z -= (p[1] - was[1]) / scale();
      hold(); draw();
    }
  });
  canvas.addEventListener('pointerup', (e) => {
    const tap = fingers.size === 1 && moved < 6;
    fingers.delete(e.pointerId); apart = 0;
    if (!tap || !map) return;
    const p = find(...here(e), e.pointerType === 'touch' ? 26 : 16);
    if (p) choose(p); else { const [x, z] = back(...here(e)); go({ x, z, zoom: Math.min(14, view.zoom * 1.8) }); }
  });
  ['pointercancel', 'pointerleave'].forEach((n) => canvas.addEventListener(n, (e) => { fingers.delete(e.pointerId); apart = 0; if (over) { over = null; draw(); } }));
  // The wheel moves the page, until you've clicked on the map.
  canvas.addEventListener('wheel', (e) => { if (document.activeElement === canvas) { e.preventDefault(); zoom(Math.exp(-e.deltaY * 0.0016), ...here(e)); } }, { passive: false });
  canvas.addEventListener('keydown', (e) => {
    const step = 900 / view.zoom, by = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
    if (by) { going++; view.x += by[0]; view.z += by[1]; hold(); draw(); } else if (e.key === '+' || e.key === '=') zoom(1.4); else if (e.key === '-') zoom(1 / 1.4); else return;
    e.preventDefault();
  });
  $('[data-in]').addEventListener('click', () => zoom(1.6));
  $('[data-out]').addEventListener('click', () => zoom(1 / 1.6));
  $('[data-whole]').addEventListener('click', () => go({ x: 0, z: 0, zoom: 1 }));
  $('[data-drive]').addEventListener('click', drive);
  $('[data-settle]').addEventListener('click', () => { home = chosen; route = null; raised = performance.now(); flutter(); $('[data-where]').textContent = `Your flag's up. Change it below.`; draw(); });
  $('[data-surprise]').addEventListener('click', () => {
    const all = map.places.filter((p) => p.kind === 'claim' && p !== chosen);
    choose(all[Math.floor(Math.random() * all.length)]);
  });
  const show = $('[data-show]');
  show.innerHTML = SHOW.map(([k, n]) => `<button type="button" aria-pressed="${shown.has(k.split(' ')[0])}">${n}</button>`).join('');
  show.addEventListener('click', (e) => {
    const i = [...show.children].indexOf(e.target);
    if (i < 0) return;
    const on = e.target.getAttribute('aria-pressed') !== 'true';
    e.target.setAttribute('aria-pressed', on);
    SHOW[i][0].split(' ').forEach((k) => shown[on ? 'add' : 'delete'](k));
    draw();
  });
  document.addEventListener('banner', (e) => { flag = e.detail; if (home) draw(); });
  document.addEventListener('pick-city', (e) => { const p = map && map.places.find((q) => q.name === e.detail); if (p) choose(p); });

  new ResizeObserver(() => {
    size = canvas.clientWidth; dots = Math.min(2, devicePixelRatio || 1);
    canvas.width = canvas.height = Math.round(size * dots);
    paint();
  }).observe(canvas);
  fetch('map.json').then((r) => r.json()).then((m) => {
    m.places = m.places.map(([name, kind, x, z, about]) => ({ name, kind, x, z, about }));
    map = m;
    draw();
    document.fonts.ready.then(draw);
  }).catch(() => { box.hidden = true; });
}
