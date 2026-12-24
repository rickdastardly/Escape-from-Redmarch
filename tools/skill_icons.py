"""Icons for the skills and level badges (assets/icons/skills/*.png).

Glyphs are from game-icons.net (CC BY 3.0), taken from the npm package @iconify-json/game-icons:
  python3 tools/skill_icons.py <package>/icons.json <chrome-headless-shell>
Weapon masteries use this game's own gun pictures (assets/icons/<gun>.png) in the same cream ink.
"""
import json, os, subprocess, sys, tempfile
import numpy as np
from PIL import Image, ImageFilter

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = HERE + '/assets/icons/skills/'
S = 160   # drawn at this, shown at 48 to 96
# skill: (glyph, group, size of the glyph in the tile)
GLYPHS = {
    'endurance': ('run', 'body', .66), 'strength': ('biceps', 'body', .66), 'vitality': ('heart-beats', 'body', .62),
    'grit': ('mailed-fist', 'body', .62), 'metabolism': ('stomach', 'body', .62), 'awareness': ('human-ear', 'body', .62),
    'felling': ('axe-in-log', 'body', .66),
    'marksmanship': ('on-target', 'combat', .66), 'recoil': ('gunshot', 'combat', .66), 'handling': ('hand-grip', 'combat', .62),
    'magazines': ('machine-gun-magazine', 'combat', .66), 'throwing': ('throwing-ball', 'combat', .66),
    'melee': ('crossed-axes', 'combat', .66), 'armour': ('kevlar-vest', 'combat', .62), 'leadership': ('rally-the-troops', 'combat', .66),
    'medicine': ('bandage-roll', 'field', .62), 'stealth': ('footsteps', 'field', .66), 'scavenging': ('backpack', 'field', .62),
    'guncare': ('monkey-wrench', 'field', .64), 'building': ('hammer-nails', 'field', .66), 'crafting': ('anvil', 'field', .66),
    'bartering': ('shaking-hands', 'field', .68), 'driving': ('steering-wheel', 'field', .62),
}
GUNS = {'m_rifle': 'rifle', 'm_ak74m': 'ak74m', 'm_aks74u': 'aks74u', 'm_slr': 'slr', 'm_mr133': 'mr133', 'm_vss': 'vss', 'm_pistol': 'pistol', 'm_makarov': 'makarov'}
# Top and bottom of the plate, and its rim, for each group.
PLATE = {'body': ('#4a2c26', '#241512', '#8f5a4b'), 'combat': ('#30393f', '#161b1f', '#6f838f'), 'field': ('#37402a', '#1a2013', '#7f8f5c'), 'mastery': ('#473a22', '#211a0e', '#a5874d')}
INK = ('#f4eedb', '#cfc6ab')

def plate(group):
    a, b, rim = PLATE[group]
    return (f'<defs><linearGradient id="p{group}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient>'
            f'<linearGradient id="r{group}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{rim}"/><stop offset="1" stop-color="{rim}" stop-opacity=".35"/></linearGradient></defs>'
            # Corners cut like a stamped tag.
            f'<path d="M18 3H142L157 18V142L142 157H18L3 142V18Z" fill="url(#p{group})" stroke="url(#r{group})" stroke-width="3"/>'
            f'<path d="M20 8H140L152 20V60Q80 84 8 60V20Z" fill="#fff" opacity=".045"/>')

def tile(group, inner):
    return f'<svg width="{S}" height="{S}" viewBox="0 0 160 160">{plate(group)}{inner}</svg>'

def badge(n):
    """Level badges: a shield of dark steel, then bronze, silver and gold, with more chevrons."""
    rims = ['#7d7a6c', '#8a7f62', '#a8794a', '#b98a4e', '#b8bcc0', '#d2d6da', '#d9b04d', '#f0ca62']
    rim = rims[n]; bars = n % 4 + 1 if n < 4 else (n - 4) % 4 + 1
    ch = ''.join(f'<path d="M44 {128 - i * 13}L80 {112 - i * 13}L116 {128 - i * 13}V{137 - i * 13}L80 {121 - i * 13}L44 {137 - i * 13}Z" fill="{rim}"/>' for i in range(0))
    pips = ''.join(f'<path d="M{80 + (i - (bars - 1) / 2) * 20 - 7} 130l7 -9 7 9 -7 9Z" fill="{rim}"/>' for i in range(bars))
    wings = '' if n < 4 else f'<path d="M12 40L2 52 14 104 26 118V48Z M148 40L158 52 146 104 134 118V48Z" fill="{rim}" opacity=".8"/>'
    return (f'<svg width="{S}" height="{S}" viewBox="0 0 160 160"><defs><linearGradient id="b{n}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3a3d36"/><stop offset="1" stop-color="#14160f"/></linearGradient></defs>{wings}'
            f'<path d="M80 5L136 25V92C136 124 110 146 80 156C50 146 24 124 24 92V25Z" fill="url(#b{n})" stroke="{rim}" stroke-width="5" stroke-linejoin="round"/>'
            f'<path d="M80 14L128 31V60Q80 78 32 60V31Z" fill="#fff" opacity=".05"/>{ch}{pips}</svg>')

def main(icons, chrome):
    lib = json.load(open(icons)); w0 = lib.get('width', 512)
    cells, names = [], []
    for name, (glyph, group, k) in GLYPHS.items():
        i = lib['icons'][glyph]; w = i.get('width', w0); s = 160 * k / w; o = (160 - 160 * k) / 2
        body = i['body'].replace('currentColor', f'url(#ink)')
        ink = f'<defs><linearGradient id="ink" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="{w}"><stop offset="0" stop-color="{INK[0]}"/><stop offset="1" stop-color="{INK[1]}"/></linearGradient></defs>'
        cells.append(tile(group, f'{ink}<g transform="translate({o} {o + 3}) scale({s})" opacity=".55" style="filter:brightness(0)">{body}</g><g transform="translate({o} {o}) scale({s})">{body}</g>')); names.append(name)
    for name in GUNS:
        cells.append(tile('mastery', '')); names.append(name)
    for n in range(8):
        cells.append(badge(n)); names.append(f'badge{n}')
    cols = 6; rows = -(-len(cells) // cols)
    # (Each in its own frame, so their gradients don't share ids.)
    html = '<style>*{margin:0;padding:0}body{width:%dpx;font-size:0}img{width:%dpx;height:%dpx}</style>' % (cols * S, S, S)
    import base64
    html += ''.join(f'<img src="data:image/svg+xml;base64,{base64.b64encode(c.replace("<svg ", "<svg xmlns=\"http://www.w3.org/2000/svg\" ").encode()).decode()}">' for c in cells)
    d = tempfile.mkdtemp(); open(d + '/a.html', 'w').write(html)
    subprocess.run([chrome, '--headless', '--no-sandbox', '--disable-gpu', '--hide-scrollbars', '--default-background-color=00000000', f'--window-size={cols * S},{rows * S}', f'--screenshot={d}/a.png', f'file://{d}/a.html'], check=True, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
    sheet = Image.open(d + '/a.png').convert('RGBA')
    os.makedirs(OUT, exist_ok=True)
    for i, name in enumerate(names):
        im = sheet.crop((i % cols * S, i // cols * S, i % cols * S + S, i // cols * S + S))
        if name in GUNS:
            im = gun(im, Image.open(HERE + f'/assets/icons/{GUNS[name]}.png').convert('RGBA'))
        im.save(OUT + name + '.png')
    print(len(names), 'icons')

def gun(tile, pic):
    """The gun's own picture in cream ink, brightest where the light falls."""
    pic = pic.crop(pic.getbbox())
    pic = pic.rotate(18, expand=True, resample=Image.BICUBIC); pic = pic.crop(pic.getbbox())
    k = 132 / max(pic.size); pic = pic.resize((round(pic.width * k), round(pic.height * k)), Image.LANCZOS)
    a = np.asarray(pic).astype(np.float32); lum = a[..., :3].mean(-1); on = a[..., 3] > 128
    lo, hi = np.percentile(lum[on], [5, 97]); l = np.clip((lum - lo) / (hi - lo), 0, 1) ** .8
    c0, c1 = np.array([118, 104, 74.]), np.array([250, 244, 224.])
    rgb = c0 + (c1 - c0) * l[..., None]
    ink = Image.fromarray(np.dstack([rgb, a[..., 3]]).astype(np.uint8), 'RGBA')
    at = ((160 - ink.width) // 2, (160 - ink.height) // 2)
    sh = Image.new('RGBA', tile.size); sh.paste((0, 0, 0, 150), (at[0], at[1] + 4), ink.split()[3]); sh = sh.filter(ImageFilter.GaussianBlur(2.5))
    out = Image.alpha_composite(tile, sh); top = Image.new('RGBA', tile.size); top.paste(ink, at)
    return Image.alpha_composite(out, top)

if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2])
