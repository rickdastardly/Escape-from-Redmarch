#!/usr/bin/env python3
"""Writes the map files of the seven territories round Hollow Pines (assets/map/*.ron).

The cities, towns, lakes and roads are placed by hand below. Villages, farms and everything smaller
are only named here, and put wherever in their territory there's room for them, clear of the roads
and of each other. Run it from the top of the repository, then `cargo test region`.

Adding to a list moves whatever comes after it, so once a build is out, add things to the .ron files
themselves instead, at the end.
"""
import math, random

EDGE = 3440
CORE = 2130
LANDS = {
    "cinderlands": dict(
        name="Cinderlands", about="Terraces, slag and a steelworks that still smokes.", at=(-2900, 420),
        lakes=[("Slag Pond", (-3330, -330), 62), ("Quench Water", (-2420, 1010), 84)],
        cities=[("Cinderbrook", (-2900, 420), 0.0, "Steel", 201)],
        towns=[("Ironholt", (-2760, -1130), 1.45, 3, 2, 3, 211), ("Slagton", (-2960, 1560), 1.62, 3, 3, 3, 212)],
        villages=["Ashfold", "Tinderley", "Emberwick", "Colliers Row"],
        spots=dict(Farm=["Bellows Farm", "Cinder Farm"], Station=["Furnace Fuel"], Sawmill=["Charcoal Mill"], Depot=["Gantry Post", "Depot Twelve"], Church=["St Barbara's"], Camp=6,
                   Yard=["Foundry Yard", "Tanner's Yard"], Quarry=["Blackstone Quarry", "Ironstone Cut"], Stockade=["The Boxes"], Ruin=["Ironmaster's House"], Hilltop=["Beacon Hill"], Mast=["Cinder Mast"]),
        roads=[
            ("Border Road", [("At", -2036, 350), ("At", -2200, 380), ("Gate", "Cinderbrook", "East")]),
            ("Foundry Road", [("Gate", "Cinderbrook", "West"), ("At", -3560, 330), ("At", -3800, 300), ("At", -4084, 290)]),
            ("Iron Road", [("Gate", "Cinderbrook", "North"), ("At", -2830, -330), ("At", -2790, -640), ("Gate", "Ironholt", "East")]),
            ("Iron Road", [("Gate", "Cinderbrook", "South"), ("At", -2930, 1130), ("Gate", "Slagton", "West")]),
        ]),
    "the_wells": dict(
        name="The Wells", about="Avenues, a palace, and springs under everything.", at=(-2800, -2500),
        lakes=[("Lady's Well", (-3370, -2020), 58), ("Spa Water", (-2220, -2330), 76)],
        cities=[("Queenswell", (-2850, -2480), 0.12, "Capital", 202)],
        towns=[("Brindle Cross", (-1620, -2720), -0.1, 3, 2, 3, 213)],
        villages=["Fairspring", "Queen's Acre", "Whitlow"],
        spots=dict(Farm=["Orchard Farm", "Walnut Farm", "Dairy Farm"], Station=["Spa Fuel"], Sawmill=["Limewood Mill"], Depot=["Highgate Post"], Church=["St Helen's Well"], Camp=5,
                   Garden=["The Rose Garden", "Physic Garden", "Kitchen Garden"], Ruin=["Bath House Ruin", "Lodge Ruin"], Shore=["Wellside"], Hilltop=["Queen's Mount"]),
        roads=[
            ("Iron Road", [("Gate", "Ironholt", "West"), ("At", -2800, -1620), ("At", -2820, -1880), ("Gate", "Queenswell", "South")]),
            ("Spa Road", [("Gate", "Queenswell", "East"), ("At", -2200, -2590), ("At", -1960, -2660), ("Gate", "Brindle Cross", "West")]),
            ("Spa Road", [("Gate", "Queenswell", "West"), ("At", -3560, -2560), ("At", -3800, -2600), ("At", -4084, -2620)]),
        ]),
    "orrin_vale": dict(
        name="Orrin Vale", about="A walled city round its cathedral.", at=(-500, -2900),
        lakes=[("Chapter Water", (240, -2560), 70), ("Pilgrim Mere", (-1080, -3280), 82)],
        cities=[("Saint Orrin", (-470, -2920), 0.2, "Walled", 203)],
        towns=[("Thornwick", (1060, -2800), 0.15, 3, 3, 3, 214)],
        villages=["Abbotsley", "Candlewick", "Monk's Halt", "Vesper"],
        spots=dict(Farm=["Glebe Farm", "Tithe Farm", "Priory Farm"], Station=["Pilgrim Fuel"], Sawmill=["Abbey Mill"], Depot=["Watchtower Post"], Church=["The Hermitage", "St Orrin's Rest"], Camp=6,
                   Hilltop=["Gallows Hill", "Bell Hill"], Ruin=["Old Abbey", "Tithe Barn"], Garden=["Cloister Garden"], Yard=["Mason's Yard"], Quarry=["Chapel Quarry"]),
        roads=[
            ("North Road", [("At", -300, -2036), ("At", -330, -2240), ("Gate", "Saint Orrin", "South")]),
            ("Spa Road", [("Gate", "Brindle Cross", "East"), ("At", -1250, -2830), ("At", -1000, -2960), ("Gate", "Saint Orrin", "West")]),
            ("Pilgrim Road", [("Gate", "Saint Orrin", "East"), ("At", 100, -2830), ("At", 420, -2880), ("Gate", "Thornwick", "West")]),
            ("Pilgrim Road", [("Gate", "Saint Orrin", "North"), ("At", -540, -3400), ("At", -520, -3700), ("At", -520, -4084)]),
        ]),
    "the_marches": dict(
        name="The Marches", about="A ring of barracks and the Garrison's keep.", at=(2750, -2700),
        lakes=[("Sentry Water", (2210, -2160), 74), ("Cannon Pool", (3330, -2060), 56)],
        cities=[("Fort Aldous", (2780, -2720), -0.15, "Citadel", 204)],
        towns=[("Highmoor", (2560, -1420), 1.5, 3, 2, 3, 215)],
        villages=["Bastion Green", "Muster", "Drumlow"],
        spots=dict(Farm=["Ration Farm", "Colonel's Farm"], Station=["Garrison Fuel"], Sawmill=["Palisade Mill"], Depot=["Battery Point", "Depot Twenty", "Redoubt Camp"], Church=["Garrison Chapel"], Camp=5,
                   Mast=["Signal Hill", "Relay Mast"], Hilltop=["Gunner's Knoll", "The Redoubt"], Stockade=["Supply Pound"], Yard=["Parade Yard"], Quarry=["Rampart Quarry"]),
        roads=[
            ("Pilgrim Road", [("Gate", "Thornwick", "East"), ("At", 1600, -2760), ("At", 2000, -2650), ("Gate", "Fort Aldous", "West")]),
            ("March Road", [("Gate", "Fort Aldous", "South"), ("At", 2740, -2050), ("At", 2600, -1800), ("Gate", "Highmoor", "West")]),
            ("March Road", [("Gate", "Fort Aldous", "East"), ("At", 3500, -2830), ("At", 3760, -2850), ("At", 4084, -2860)]),
        ]),
    "merrow_coast": dict(
        name="Merrow Coast", about="Painted houses round a deep harbour.", at=(2900, 900),
        lakes=[("Merrow Bay", (2880, 1290), 312), ("Gull Lagoon", (3330, 180), 66), ("Saltern", (2400, 1900), 52)],
        cities=[("Port Merrow", (2880, 910), 0.0, "Harbour", 205)],
        towns=[("Stanmoor", (2560, -420), 1.6, 3, 2, 3, 216), ("Gullhaven", (3060, 2150), 0.1, 3, 3, 3, 217)],
        villages=["Netherquay", "Driftwick", "Cobble Cove", "Sandle"],
        spots=dict(Farm=["Samphire Farm", "Windward Farm"], Station=["Harbour Fuel"], Sawmill=["Shipwright's Mill"], Depot=["Customs Post"], Church=["The Mariners' Chapel"], Camp=6,
                   Shore=["Lagoon Side", "Saltern Hut"], Stockade=["Container Pound", "Wharf Pound"], Hilltop=["Lookout Point"], Yard=["Net Yard", "Kelp Yard"], Mast=["Coast Mast"]),
        roads=[
            ("Ridge Road", [("At", 2036, -600), ("At", 2150, -560), ("At", 2360, -590), ("Gate", "Stanmoor", "West")]),
            ("Coast Road", [("Gate", "Highmoor", "East"), ("At", 2500, -1080), ("At", 2360, -820), ("At", 2360, -590)]),
            ("Coast Road", [("Gate", "Stanmoor", "East"), ("At", 2640, -80), ("At", 2800, 180), ("Gate", "Port Merrow", "North")]),
            ("Border Road", [("At", 2036, 900), ("At", 2230, 900), ("At", 2500, 1000), ("Gate", "Port Merrow", "West")]),
            ("Bay Road", [("Gate", "Port Merrow", "East"), ("At", 3260, 1010), ("At", 3400, 1120), ("At", 3450, 1330), ("At", 3380, 1640), ("At", 3130, 1860), ("Gate", "Gullhaven", "North")]),
        ]),
    "varn_flats": dict(
        name="Varn Flats", about="Tower blocks, tram lines and flat wind.", at=(200, 2950),
        lakes=[("Cooling Pond", (900, 2420), 72), ("Willow Water", (-620, 3380), 64), ("Long Reach", (1370, 3310), 90)],
        cities=[("Varnholt", (190, 2900), 0.0, "Heights", 206)],
        towns=[("Marlow End", (1960, 2800), -0.12, 3, 3, 4, 218)],
        villages=["Flatwick", "Pylon Row", "Broadacre", "Sluice"],
        spots=dict(Farm=["Collective Farm", "Number Nine Farm", "Polder Farm"], Station=["Ring Road Fuel", "Varn Fuel"], Sawmill=["Board Mill"], Depot=["Transformer Post"], Church=["St Varn's"], Camp=6,
                   Mast=["Television Mast"], Yard=["Tram Yard", "Builders' Yard", "Brickworks Yard"], Stockade=["Freight Pound"], Garden=["The Allotments"], Shore=["Willow Landing"], Quarry=["Clay Pit"]),
        roads=[
            ("Gate Road", [("At", 100, 2036), ("At", 110, 2230), ("Gate", "Varnholt", "North")]),
            ("Flats Road", [("Gate", "Varnholt", "East"), ("At", 900, 2860), ("At", 1400, 2900), ("Gate", "Marlow End", "West")]),
            ("Flats Road", [("Gate", "Marlow End", "East"), ("At", 2420, 2660), ("At", 2700, 2420), ("Gate", "Gullhaven", "West")]),
            ("Flats Road", [("Gate", "Varnholt", "South"), ("At", 260, 3500), ("At", 250, 3750), ("At", 250, 4084)]),
        ]),
    "sallow_fen": dict(
        name="Sallow Fen", about="A long street that burned, and the fen coming up it.", at=(-2800, 2700),
        lakes=[("Sallow Mere", (-3340, 2180), 88), ("Drowned Fields", (-2160, 2420), 96), ("Leech Pool", (-3300, 3230), 54)],
        cities=[("Sallowmere", (-2780, 2720), 0.18, "Burnt", 207)],
        towns=[("Fenwick Cross", (-1330, 2800), 0.12, 3, 2, 2, 219)],
        villages=["Reedham End", "Osier", "Mireside", "Sedgeley"],
        spots=dict(Farm=["Withy Farm", "Drain Farm"], Station=["Fen Fuel"], Sawmill=["Osier Mill"], Depot=["Pumping Post"], Church=["St Guthric's", "The Drowned Chapel"], Camp=7,
                   Ruin=["Shelled Manor", "Burnt Grange", "The Schoolhouse"], Shore=["Eel Landing", "Mere Landing"], Hilltop=["Dry Hill"], Stockade=["Relief Pound"], Garden=["Vicarage Garden"]),
        roads=[
            ("Iron Road", [("Gate", "Slagton", "East"), ("At", -2990, 1960), ("At", -2860, 2250), ("Gate", "Sallowmere", "North")]),
            ("Fen Road", [("Gate", "Sallowmere", "East"), ("At", -2080, 2830), ("At", -1700, 2790), ("Gate", "Fenwick Cross", "West")]),
            ("Fen Road", [("Gate", "Fenwick Cross", "East"), ("At", -900, 2880), ("At", -500, 2890), ("Gate", "Varnholt", "West")]),
            ("Fen Road", [("Gate", "Sallowmere", "South"), ("At", -2760, 3420), ("At", -2750, 3700), ("At", -2750, 4084)]),
        ]),
}
ORDER = ["cinderlands", "orrin_vale", "merrow_coast", "varn_flats", "the_marches", "sallow_fen", "the_wells"]
# How much room each kind takes, from its middle.
ROOM = dict(village=64, Farm=40, Station=30, Sawmill=40, Depot=50, Church=36, Camp=16)
CLAIMS = ["Hilltop", "Shore", "Ruin", "Yard", "Quarry", "Mast", "Stockade", "Garden"]
CITY = 330
# Put somewhere else, because `cargo test terrain_suits` found the first place too steep to get to.
AGAIN = {'Clay Pit': 1, 'Cobble Cove': 1, 'Depot Twelve': 1, 'Net Yard': 1, "St Guthric's": 1, "St Varn's": 1, "Tanner's Yard": 1, 'Television Mast': 1, 'The Boxes': 1, "Builders' Yard": 1}


def near(a, b, p):
    d = (b[0] - a[0], b[1] - a[1])
    l = d[0] ** 2 + d[1] ** 2 or 1
    t = max(0, min(1, ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l))
    return math.dist(p, (a[0] + d[0] * t, a[1] + d[1] * t))


def main():
    rng = random.Random(28)
    where = {c[0]: c[1] for l in LANDS.values() for c in l["cities"] + l["towns"]}
    lines = [[where[q[1]] if q[0] == "Gate" else q[1:] for q in r[1]] for l in LANDS.values() for r in l["roads"]]
    rounds = [(c[1], CITY) for l in LANDS.values() for c in l["cities"]]
    rounds += [(t[1], 40 + 34 * max(t[3], t[4]) + 20) for l in LANDS.values() for t in l["towns"]]
    lakes = [(k[1], k[2]) for l in LANDS.values() for k in l["lakes"]]
    ats = {k: l["at"] for k, l in LANDS.items()}
    seed = [300]
    # One to a lake.
    taken = []

    def road(p):
        return min(near(a, b, p) for l in lines for a, b in zip(l, l[1:]))

    def find(land, room, lo, hi, name, water=False):
        """Somewhere with `room` round it, between `lo` and `hi` metres from a road."""
        best = None
        rng = random.Random(f"{land} {name} {AGAIN.get(name, 0)}")
        for _ in range(6000):
            if water:
                c, r = rng.choice([k[1:] for k in LANDS[land]["lakes"] if k[2] < 200 and k[1] not in taken])
                a = rng.uniform(0, math.tau)
                p = (c[0] + math.cos(a) * (r * 1.55 + room), c[1] + math.sin(a) * (r * 1.55 + room))
            else:
                p = (rng.uniform(-EDGE, EDGE), rng.uniform(-EDGE, EDGE))
            if max(map(abs, p)) < CORE or max(map(abs, p)) > EDGE:
                continue
            if min(ats, key=lambda k: math.dist(ats[k], p)) != land:
                continue
            d = road(p)
            if not lo + room < d < hi + room:
                continue
            if any(math.dist(p, c) < r * (1.5 if r < 200 else 1.25) + room for c, r in lakes):
                continue
            # A track can get to it.
            a, b = min(((a, b) for l in lines for a, b in zip(l, l[1:])), key=lambda q: near(*q, p))
            t = max(0, min(1, ((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1])) / math.dist(a, b) ** 2))
            to = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
            if any(near(p, to, c) < min(r * (1.8 if r < 200 else 1.3), math.dist(p, c) - 2) for c, r in lakes):
                continue
            if water and math.dist(to, c) < math.dist(p, c) + 20 or any(near(p, to, c) < r + 14 for c, r in rounds if math.dist(to, c) > r):
                continue
            gap = min(math.dist(p, c) - r - room for c, r in rounds)
            if gap > 45 and (best is None or gap > best[0]):
                # Spread out, but not so far as to be a grid.
                best = (gap, p, water and c)
                if gap > 170:
                    break
        if best is None:
            raise SystemExit(f"no room in {land}")
        if water:
            taken.append(best[2])
        rounds.append((best[1], room))
        return tuple(round(v) for v in best[1])

    def next_seed():
        seed[0] += 1
        return seed[0]

    for key in ORDER:
        l = LANDS[key]
        villages = [f'        (name: "{v}", at: {find(key, ROOM["village"], 30, 420, v)}, heading: {rng.uniform(-1.5, 1.5):.2f}, length: {rng.randrange(58, 92)}, seed: {next_seed()}),' for v in l["villages"]]
        spots = []
        for kind, names in l["spots"].items():
            claim = kind in CLAIMS
            for name in ["Scav camp"] * names if kind == "Camp" else names:
                room = 34 if claim else ROOM[kind]
                lo, hi = (8, 60) if kind == "Station" else (90, 700) if kind == "Camp" or claim else (25, 330)
                if kind == "Shore":
                    lo, hi = 20, 900
                at = find(key, room, lo, hi, f'{name} {len(spots)}' if kind == "Camp" else name, water=kind == "Shore")
                spots.append(f'        (kind: {f"Claim({kind})" if claim else kind}, name: "{name}", at: {at}, seed: {next_seed()}),')
        stop = lambda q: f'Gate("{q[1]}", {q[2]})' if q[0] == "Gate" else f"At({q[1]}, {q[2]})"
        out = [f"// {l['name']}, one of the territories round Hollow Pines. The same kind of file as hollow_pines.ron.", "(", f'    name: "{l["name"]}",', f'    about: "{l["about"]}",', f"    at: {l['at']},", "    lakes: ["]
        out += [f'        (name: "{n}", at: {a}, r: {r}{", full: true" if r > 200 else ""}),' for n, a, r in l["lakes"]]
        out += ["    ],", "    cities: ["] + [f'        (name: "{n}", at: {a}, heading: {h}, plan: {p}, seed: {s}),' for n, a, h, p, s in l["cities"]]
        out += ["    ],", "    towns: ["] + [f'        (name: "{n}", at: {a}, heading: {h}, streets: {st}, blocks: {bl}, floors: {f}, seed: {s}),' for n, a, h, st, bl, f, s in l["towns"]]
        out += ["    ],", "    villages: ["] + villages + ["    ],", "    roads: ["]
        out += [f'        (name: "{n}", points: [{", ".join(map(stop, pts))}]),' for n, pts in l["roads"]]
        out += ["    ],", "    spots: ["] + spots + ["    ],", ")", ""]
        open(f"assets/map/{key}.ron", "w").write("\n".join(out))


main()
