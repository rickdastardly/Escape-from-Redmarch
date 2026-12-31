//! People worth knowing. Each is out there somewhere with a story and something they need; help
//! them out and they'll come with you, two at a time, or hold a site for you.

use crate::{
    Interact, Interactable, Notify, UiMode, WorldRng,
    ai::{Role, Scav, ScavAssets, spawn_for},
    deeds::Deed,
    factions::{Pick, Side, Ties, site},
    items::{Inventory, Item, ItemId},
    physics::Colliders,
    player::{Player, Vitals},
    region::{PlaceKind, REGION, SpotKind},
    sky::DayClock,
    story::{carried, give, take},
    terrain::Terrain,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// What somebody's good at.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Knack {
    /// Patches you up between fights.
    Medic,
    /// Marks whoever's about on your map.
    Lookout,
    /// Gets you better prices.
    Haggler,
    /// Harder to put down than most.
    Tough,
    /// Has something for you every day.
    Brings(ItemId, u32),
}

impl Knack {
    fn says(self) -> String {
        match self {
            Knack::Medic => "Medic: patches you up between fights".into(),
            Knack::Lookout => "Lookout: marks anybody within 70 m on your map".into(),
            Knack::Haggler => "Haggler: 5% off with everyone while they're with you".into(),
            Knack::Tough => "Hard as nails: takes twice the punishment".into(),
            Knack::Brings(id, n) => format!("Provider: {n} x {} for you every day", id.def().name),
        }
    }
}

pub struct Soul {
    pub id: &'static str,
    pub name: &'static str,
    /// What they are.
    pub was: &'static str,
    /// A place by its name: they're to be found just by it.
    pub near: &'static str,
    /// Which body (a file in assets/characters), and what they carry.
    face: &'static str,
    gun: ItemId,
    pub knack: Knack,
    want: (ItemId, u32),
    /// Before they know you, when you've brought it, and three things they'll tell you.
    hello: &'static str,
    joins: &'static str,
    tells: [&'static str; 3],
}

use ItemId::*;
pub static PEOPLE: [Soul; 36] = [
    // Hollow Pines.
    Soul { id: "tobin", name: "Tobin Ash", was: "Forester", near: "Hagg Sawmill", face: "folk_wood", gun: Mr133, knack: Knack::Brings(Wood, 15), want: (CannedStew, 2),
        hello: "Mind the stump. I've been up here since the mill stopped, and I've eaten nothing but mushrooms for nine days. Two tins of stew and I'd follow you into the lake.",
        joins: "Hot. It's actually hot. Right. I know every tree between here and the ridge. Where are we going?",
        tells: ["You want to know when somebody's coming? Watch the crows, not the path.", "My gran planted half this wood. She'd say it's looking after itself fine without us.", "The Garrison wanted the mill for coffins. I took the blade out and dropped it down the well."] },
    Soul { id: "wren", name: "Wren Halloway", was: "Post rider", near: "St Osyth's", face: "folk_drover", gun: Pistol, knack: Knack::Lookout, want: (Bandage, 4),
        hello: "Don't come any closer. Sorry. Sorry. I came off the bike and it won't stop weeping. Have you got anything clean? Four bandages would see me right.",
        joins: "Look at that. It's a leg again. I've still got letters for half the villages, so I know the roads. You'll want somebody who looks up.",
        tells: ["I've a letter for Port Merrow I've carried since the first week. I read it. I shouldn't have.", "The trick with roads is to stop before the bend, not after it.", "Did you know they still ring the bells in Saint Orrin? You can hear them from the North Road if the wind's kind."] },
    Soul { id: "hob", name: "Hob Pickering", was: "Poacher", near: "Moor Chapel", face: "scav_flannel", gun: Rifle, knack: Knack::Tough, want: (Ammo762, 40),
        hello: "I count three of them down that lane, and I've four rounds left. You'll see the problem. Forty more and there's no problem.",
        joins: "That's more like it. I've been shot twice, kicked by a horse, and married. Nothing out here worries me.",
        tells: ["The keeper on Garth Farm chased me for eleven years. I buried him last spring. I still go round by the hedge.", "Never sleep where you've eaten.", "People call it poaching. The deer never complained about the paperwork."] },
    // Cinderlands.
    Soul { id: "sable", name: "Sable Crowe", was: "Foundry hand", near: "St Barbara's", face: "folk_fitter", gun: Aks74u, knack: Knack::Brings(MetalParts, 4), want: (Medkit, 1),
        hello: "If you're Tide, get on with it. If you're not, my brother's inside and he's burning up. They won't let us near the infirmary. I need a medkit, a real one.",
        joins: "It broke in the night. He's asking for soup. I owe you a life, and I pay what I owe. I was Tide once. I know how they think.",
        tells: ["They paint the trucks red so nobody argues about whose they are. It isn't blood. Mostly.", "Number two furnace never went out. Somebody feeds it every night. Nobody will say who.", "You leave the Tide once. You don't get a second go at it."] },
    Soul { id: "dunmore", name: "Pat Dunmore", was: "Bus driver", near: "Furnace Fuel", face: "scav_worker", gun: Mr133, knack: Knack::Brings(FuelCan, 1), want: (Batteries, 4),
        hello: "Thirty one years on the forty-two and I've never left a passenger behind. She's out the back, sound as a bell, flat as a pancake. Four batteries would wake her up.",
        joins: "Hear that? That's her. She won't go far without a road, but there's diesel in the tank that wants drinking. Hop on.",
        tells: ["Cinderbrook Terminus, Ashfold, Tinderley, then back by the slag pond. I could do it blind. I have done it in fog.", "The last run, everybody got off at the bridge and thanked me. Every one. I think about that.", "People leave all sorts on a bus. I've a drawer of umbrellas."] },
    Soul { id: "ember", name: "Ember Voss", was: "Tide runner", near: "Cinder Farm", face: "folk_runner", gun: Aks74u, knack: Knack::Haggler, want: (Cash, 250),
        hello: "Two hundred and fifty. That's what they say I owe. If I turn up without it they'll take a finger, and I'm fond of the set. Lend it me and I'm yours.",
        joins: "Paid in full, and you should have seen the face on him. I can sell sand in a quarry, me. Let me do the talking.",
        tells: ["First price is an insult. Second one's a joke. Third one's the price.", "Everyone thinks the Tide's an army. It's a debt. That's all it ever was.", "I've a sister in Queenswell who tells people I'm dead. Fair enough."] },
    // Merrow Coast.
    Soul { id: "isla", name: "Isla Marrack", was: "Harbour pilot", near: "The Mariners' Chapel", face: "folk_skipper", gun: Pistol, knack: Knack::Lookout, want: (WeaponLight, 1),
        hello: "The light's been out six weeks and there's boats still trying. I sit up here with a lamp like it's two hundred years ago. A proper torch, one of those that clip on a rifle. That'd do it.",
        joins: "They saw it from the bay. Two boats, in and safe. I've spent my life spotting things before they hit people. You could use that.",
        tells: ["Fog comes in at walking pace. You can always beat it if you don't stop to look.", "My father could smell rocks. I thought he was joking until I could do it.", "There's a ship on the bar with her lights still on. Nobody's been aboard. Nobody wants to say why."] },
    Soul { id: "bram", name: "Bram Teague", was: "Docker", near: "Shipwright's Mill", face: "folk_wood", gun: Mr133, knack: Knack::Tough, want: (Painkillers, 2),
        hello: "Back's gone. Forty years of crates and it goes picking up a kettle. Something for the pain, friend, two lots, and I'll carry you home if you like.",
        joins: "Oh, that's lovely. That's lovely. I can stand up straight. I haven't been this tall since I was fifty.",
        tells: ["The Union isn't a gang. It's a tea rota with rifles.", "I've unloaded everything there is. Bananas, tractors, a giraffe once.", "They'll offer you fish. Say yes. It's rude not to, and it's good fish."] },
    Soul { id: "nerys", name: "Nerys Coyle", was: "Net maker", near: "Samphire Farm", face: "folk_jacket", gun: Mr133, knack: Knack::Brings(Cloth, 5), want: (Fiber, 25),
        hello: "Everybody wants a net and nobody wants to pick the reeds. Twenty five bundles of fibre and I'll have the whole of Cobble Cove eating by Friday.",
        joins: "Feel that knot. That'll hold a shark. Now then, my hands are free, and so am I. I'm handy with cloth.",
        tells: ["A good knot's a promise. A bad one's a story.", "My husband went out on the last tide before it all stopped. I keep his nets mended. You never know.", "The Tide came for the boats in March. We'd sunk them ourselves the night before. They're still down there, good as new."] },
    // Orrin Vale.
    Soul { id: "alder", name: "Brother Alder", was: "Bell ringer", near: "The Hermitage", face: "scav_woodsman", gun: Mr133, knack: Knack::Medic, want: (PineTea, 3),
        hello: "Peace on you. I rang the great bell of Saint Orrin for twenty years, and then I asked the Provost who it was for. So now I live here. My throat's bad. Would you have any pine tea?",
        joins: "Bless you. I had care of the infirmary before the bells. I should like to be of use to somebody who doesn't need permission.",
        tells: ["The Chapter were kind once. Fear did it. Fear and a good strong wall.", "There are eleven bells. They'll tell you twelve. Ask them about that and watch their faces.", "I don't pray much now. I listen. It comes to the same."] },
    Soul { id: "maud", name: "Maud Everley", was: "Schoolteacher", near: "Tithe Farm", face: "folk_matron", gun: Pistol, knack: Knack::Brings(Bandage, 2), want: (IntelFolder, 1),
        hello: "Eyes front. Better. I've nine children in that cellar and not one map between us. The Garrison have folders full of them. Bring me one and we can get them over the pass.",
        joins: "All nine across, and in pairs, holding hands. I counted them twice. I find I've no class to teach. I do hope you're a quick study.",
        tells: ["Your grammar is appalling, but your aim's improving.", "I had Provost Lammas when he was seven. He cried when we let the tadpoles go. I try to remember that.", "If you must swear, do it quietly and do it once."] },
    Soul { id: "finch", name: "Finch", was: "Pickpocket", near: "Pilgrim Fuel", face: "scav_tracksuit", gun: Pistol, knack: Knack::Haggler, want: (Wristwatch, 1),
        hello: "That's a nice pack. I'm only saying. Listen, I had a watch off a Chapter warden and he wants it back, and I've not got it. Any watch. He's not bright.",
        joins: "He said it kept better time than before! All right. I like you. You can have your compass back.",
        tells: ["You never look at the pocket. You look at the face and let your hand get on with it.", "I was going to rob you. I want that on record, as a compliment.", "Finch isn't my name. It's what the last fella shouted."] },
    // Sallow Fen.
    Soul { id: "osric", name: "Osric Fenn", was: "Eel catcher", near: "The Drowned Chapel", face: "folk_elder", gun: Mr133, knack: Knack::Brings(CannedStew, 2), want: (Fiber, 15),
        hello: "Stand on the grey, not the green. The green's not there. I've lost my good line down a hole, and there's a hundredweight of eel on the end of it. Fifteen lots of fibre and I'll plait another.",
        joins: "There. That's a line. Come by any time and there'll be a pot on. In fact I'll bring the pot.",
        tells: ["The chapel went down in a week. You can hear the organ when the level drops. It's only air. I tell myself it's only air.", "An eel can cross a field in the dark. People should remember that.", "Never trust a man who says he knows the fen. I've been here sixty years, and it still moves the furniture."] },
    Soul { id: "tansy", name: "Tansy Bright", was: "Herbalist", near: "St Guthric's", face: "folk_townswoman", gun: Pistol, knack: Knack::Medic, want: (EmptyBottle, 3),
        hello: "Yarrow, feverfew, bog myrtle, and nothing in the wide world to put them in. Three empty bottles. You'd be amazed what people throw away.",
        joins: "Corked and labelled. That's a whole winter, that is. You look dreadful, do you know that? Sit down. I'll come along and see to it.",
        tells: ["Everything's a poison. It's only a matter of how much and how cross you are.", "I had a shop in Sallowmere, with a bell on the door. I still hear it when I'm nearly asleep.", "The fenfolk pay in eggs. I've never been poor and I've never had change."] },
    Soul { id: "gil", name: "Gil Stroud", was: "Pump keeper", near: "Osier Mill", face: "folk_denim", gun: Rifle, knack: Knack::Tough, want: (CircuitBoard, 1),
        hello: "Four pumps kept this whole valley dry. There's one left, and it's held up by a coat hanger. If the board goes we'll be swimming. I need a circuit board, any one.",
        joins: "Listen to her go. That's an inch a day, that is. Fields by summer. I've not slept a night through in a year. Let's go somewhere with a hill.",
        tells: ["You can tell how a pump is by putting your forehead on it. People laugh. It works.", "They called me when it rained and never when it didn't. That's the job.", "The Pumping Post's got three good motors in it, and the Garrison are using them as chairs."] },
    // The Marches.
    Soul { id: "rook", name: "Corporal Rook", was: "Deserter", near: "Garrison Chapel", face: "soldier_01", gun: Ak74m, knack: Knack::Tough, want: (DogTag, 3),
        hello: "Weapon down. I'm not with them, not since Drumlow. They made us shoot. Three of mine are lying out there with the wrong names on a list. Bring me tags. Three. I'll put it right.",
        joins: "That's all of them written down properly. Thank you. I've got a rifle, a grudge and nowhere to be.",
        tells: ["Fort Aldous has walls four metres thick. I painted most of them.", "They still do parade. Every morning. There's a man who inspects the boots.", "The Colonel isn't a monster. That's the worst of it. He thinks he's the last one doing his job."] },
    Soul { id: "yarrow", name: "Jess Yarrow", was: "Sapper", near: "Colonel's Farm", face: "folk_drover", gun: Aks74u, knack: Knack::Brings(FragGrenade, 1), want: (MetalParts, 12),
        hello: "Stop there. Now one step left. Good, you've just missed breakfast. I can lift these mines and make something useful of them, but I'm out of casings. Twelve bits of metal, anything.",
        joins: "Neat as a pin. One a day, if you're careful with them. If you're not careful, one altogether.",
        tells: ["Count your steps. Then count them again going back.", "I've still got all my fingers. In my trade that's a reference.", "You hear a click, you stand still and you call me. Don't look down. Looking down never helped anybody."] },
    Soul { id: "marlow", name: "Doc Marlow", was: "Army surgeon", near: "Garrison Fuel", face: "folk_doctor", gun: Makarov, knack: Knack::Medic, want: (SurgicalKit, 1),
        hello: "I've eleven people in a petrol station and I've been sewing them up with fishing line. Get me a surgical kit, a sealed one, and there's nothing I won't do for you.",
        joins: "Eleven for eleven. I've never had that, not even in a hospital. They can walk. So can I. Shall we?",
        tells: ["Pressure first, then swear. In that order.", "I took an oath. They asked me to put it down for a while. I found I couldn't.", "You're holding that arm. Don't tell me it's fine. Everybody's always fine."] },
    // The Wells.
    Soul { id: "celia", name: "Celia Thorne", was: "Head gardener", near: "Orchard Farm", face: "folk_matron", gun: Mr133, knack: Knack::Brings(Fiber, 10), want: (LakeWater, 4),
        hello: "The orchard's a hundred and forty years old and it's dying of thirst while they argue about who owns the well. Four bottles of water, any water. Trees aren't fussy.",
        joins: "They've come back. Look, there, on the old pippin: a bud. I've pruned kings' gardens, you know. I'd rather this.",
        tells: ["Plant things. Even if you're leaving. Particularly if you're leaving.", "The spa was all gout and gossip. I used to grow the lemon that went in the gin.", "Roses are thugs. People don't realise. It's all elbows down there."] },
    Soul { id: "ivo", name: "Ivo Pell", was: "Night porter", near: "Limewood Mill", face: "folk_porter", gun: Pistol, knack: Knack::Lookout, want: (Crackers, 3),
        hello: "Shh. There's two in the mill and one on the track, and the one on the track has a cough. I've been sat here since Tuesday. You wouldn't have a biscuit?",
        joins: "Mm. Mm. That's the stuff. Thirty years on nights, me. I can hear a guest thinking about the minibar.",
        tells: ["The Grand Pump Room had two hundred and six keys. I've still got them. You'd be surprised what they open.", "People walk differently when they're up to something. Heavier, funnily enough.", "Daytime's overrated. Too many people in it."] },
    Soul { id: "agnes", name: "Sister Agnes", was: "Ward sister", near: "St Helen's Well", face: "folk_nurse", gun: Pistol, knack: Knack::Medic, want: (SalineDrip, 2),
        hello: "Boots. Thank you. I've two on the floor of a church who won't see Sunday without a drip each. If you can find me two, I shall forget I saw the rifle.",
        joins: "Pink as piglets, the pair of them. I've handed over to the day shift. I believe I've some leave owing. Six years of it.",
        tells: ["Wash your hands. I'll wait.", "The Wellkeepers mean well. It's in the name. It isn't always enough.", "I've been shouted at by consultants. A man with a gun is just a man with a gun."] },
    // Varn Flats.
    Soul { id: "lev", name: "Lev Harrow", was: "Lineman", near: "St Varn's", face: "folk_rigger", gun: Aks74u, knack: Knack::Brings(Batteries, 1), want: (Pickaxe, 1),
        hello: "See that pylon? Four hundred thousand volts, once. Now it's a clothes line. I could light this whole village with one good earth rod, but I can't dig frozen clay with a spoon. Lend me a pick.",
        joins: "One bulb. In the church. You should have seen them. They stood round it like it was a baby. Right, what else is broken?",
        tells: ["The towers at Varnholt could come back. People think it's gone. It isn't gone, it's off.", "Rule one, it's live. Rule two, it's live. There isn't a rule three.", "I've seen the whole country from up there. It looks fine. That's what gets me."] },
    Soul { id: "petra", name: "Petra Kolb", was: "Tram conductor", near: "Collective Farm", face: "folk_skipper", gun: Aks74u, knack: Knack::Haggler, want: (GoldChain, 1),
        hello: "Tickets, please. No? Nobody ever has. I'm buying a tram. Don't laugh. The man wants gold for it, one chain, and then I've a tram and he's got a necklace in a war.",
        joins: "Number nine. She's got a bell and everything. She doesn't go anywhere, but nor did the timetable. I've talked worse than you round. Let's see what they'll take off a price for a uniform.",
        tells: ["Exact change is a sign of character.", "The estates look the same until you know them. Block four had the dances. Block seven had the ghosts.", "I fined a minister once. He paid. I've got the slip framed."] },
    Soul { id: "stanis", name: "Old Stanis", was: "Boxer", near: "Polder Farm", face: "folk_elder", gun: Rifle, knack: Knack::Tough, want: (Water, 3),
        hello: "Sit. You box? No. Shame. I had sixty fights. I'm in the last one now, with this chest. Bring me water, clean, three bottles, and I'll show you how to take a punch.",
        joins: "Good. Cold. Good. Sixty one, then. In my corner, or in yours?",
        tells: ["Everybody has a plan until the bell. After the bell you've only got feet.", "They named a tram stop for me. Then they moved the stop.", "Don't fight angry. Fight bored. Angry gets tired."] },
    // The Barrows.
    Soul { id: "edda", name: "Edda Kell", was: "Archaeologist", near: "The Stone Chapel", face: "folk_jacket", gun: Pistol, knack: Knack::Lookout, want: (Pickaxe, 1),
        hello: "Careful where you put your feet, that's the ninth century. Somebody walked off with my pick, and I've a king half out of the ground. I can't very well leave him like that. Have you got one?",
        joins: "There you are, your majesty. Look at the gold on him. Well, I've waited thirty years for that, and now I've nothing in the diary. I've good eyes. Take me with you.",
        tells: ["Everyone who ever ran this country is under a hill somewhere. It's very calming.", "They buried them facing the sunrise. Then somebody always came back and turned one round. We never found out why.", "You can read a field like a page, if you catch it early with the light low."] },
    Soul { id: "corm", name: "Corm Radley", was: "Quarryman", near: "Kingsmound Farm", face: "scav_worker", gun: Mr133, knack: Knack::Brings(Stone, 15), want: (Painkillers, 2),
        hello: "I'd get up, only the wall's fallen on my foot, and I built the wall, so I've nobody to shout at. Two lots of painkillers and I'll shift it myself.",
        joins: "Ha! Off it comes. That's going to go some interesting colours. You need stone? I can get you stone. I can hardly stop myself.",
        tells: ["Rock's got a grain, same as wood. Hit it wrong all day and it'll laugh at you.", "They say if you sleep on the Queen's Barrow you wake up a poet or mad. My cousin woke up with a cold.", "A dry wall will outlast the man, his sons and the argument about whose field it is."] },
    // High Harrock.
    Soul { id: "una", name: "Una Fell", was: "Shepherd", near: "Drover's Farm", face: "folk_drover", gun: Rifle, knack: Knack::Lookout, want: (Ammo762, 30),
        hello: "Something's had four of my ewes this week, and it wasn't a dog, because a dog doesn't take the fence down first. Thirty rounds and it won't be a fifth.",
        joins: "That was the end of that. The flock can mind itself till spring, they've more sense than most. I'll walk with you a way.",
        tells: ["Sheep know the weather a day before you do. If they come down, you come down.", "On a clear morning you can see three cities from Harrock Pike. On a clear night you used to see their lights.", "I don't count them to get to sleep. I count them to get up."] },
    Soul { id: "gethin", name: "Gethin Moss", was: "Mountain rescue", near: "Hilltop Chapel", face: "folk_runner", gun: Makarov, knack: Knack::Medic, want: (Splint, 2),
        hello: "I've got two lads in here who tried the Saddle in the dark, and one good leg between the pair of them. I've used the pews already. Can you find me two splints?",
        joins: "They'll dance again. Badly, but they did before. Nobody's rung the call-out bell in a year. I think I'm waiting for something that isn't coming. Let's go to them instead.",
        tells: ["Nobody's lost. They're just somewhere they didn't mean to be.", "The hill doesn't hate you. It doesn't know you're there. That's worse, mind.", "Eat before you're hungry, stop before you're tired, and turn round before you're sure."] },
    // The Weald.
    Soul { id: "bryony", name: "Bryony Oakes", was: "Charcoal burner", near: "The Green Chapel", face: "folk_wood", gun: Mr133, knack: Knack::Brings(Wood, 20), want: (FuelCan, 1),
        hello: "I've a stack the size of a house, built just so, three weeks' work, and it's so damp it won't catch. One can of petrol. Don't tell anybody, it's cheating.",
        joins: "Smell that. Slow and blue, that's how you want it. It'll mind itself for a week. Now, you look like somebody who burns through a lot of wood.",
        tells: ["You don't get lost in the Weald. You get kept.", "There's an oak by Hartsleap with a door in it. I've knocked. I didn't wait.", "The Garrison sent sixty men in here with a map. Eleven came out, and they'd eaten the map."] },
    Soul { id: "silas", name: "Silas Thorn", was: "Gamekeeper", near: "Acorn Farm", face: "scav_woodsman", gun: Rifle, knack: Knack::Tough, want: (Bandage, 3),
        hello: "That's near enough. I've stepped in my own trap, and if you laugh I'll shoot you. Three bandages, and we never speak of it.",
        joins: "Not a word. Good. I've kept this wood for twenty six years, and I know everything in it that bites. You'd best have me along.",
        tells: ["There was a poacher called Pickering. Worst shot in the county. I let him have a deer every Christmas. Never told him.", "If the wood goes quiet, it's looking at something. Make sure it isn't you.", "Walk on the roots. Leaves tell tales."] },
    // Greyfield.
    Soul { id: "della", name: "Della Marsh", was: "Miller", near: "Windmill Farm", face: "folk_townswoman", gun: Mr133, knack: Knack::Brings(Crackers, 3), want: (Cloth, 12),
        hello: "Wind every day since March and not a sail to catch it. The whole of Greyfield's growing corn nobody can grind. Twelve bits of cloth, I don't mind what colour.",
        joins: "Round she goes! Oh, listen to her. There'll be bread in six villages by the end of the week. I bake as well, you know. You'll not go hungry with me about.",
        tells: ["Flour goes up like a bomb if you let it. People think it's a gentle trade.", "We fed Varnholt and Sallowmere both, once. They used to argue over whose turn it was to say thank you.", "My mother said a miller hears everything, because nobody thinks you can over the noise."] },
    Soul { id: "rufus", name: "Rufus Tull", was: "Auctioneer", near: "Great Barn Farm", face: "folk_porter", gun: Pistol, knack: Knack::Haggler, want: (GoldChain, 1),
        hello: "What am I bid, what am I bid? Sorry. Habit. I sold a man his own horse, and he's worked it out, and he'd like something shiny by way of apology. One gold chain, do I hear one?",
        joins: "Sold! To the gentleman with the grudge. We're square, he's gone home, and he still thinks it's a different horse. Shall we go and spend somebody's money?",
        tells: ["Never look at what you want. Look at the thing next to it, and sigh.", "I once sold a bull over the telephone to the man standing beside it.", "Going once is patience. Going twice is nerve. Gone is arithmetic."] },
    // Round the old shelter (`ROUND_THE_SHELTER`): who you meet first, and what you can find for
    // them in your first morning.
    Soul { id: "jory", name: "Jory Finn", was: "Carpenter", near: "the shelter's woodpile", face: "folk_denim", gun: Mr133, knack: Knack::Brings(Wood, 20), want: (Wood, 20),
        hello: "Oh, good, you've a hatchet. I've a saw, a hammer and forty years of knowing where to put a nail, and not one stick of dry timber. Twenty lengths, and I'll show you what a wall's meant to look like.",
        joins: "That's proper stuff, that. Straight as you like. Right, I'm yours. Pick us a bit of flat ground somewhere and I'll have a gate up before you've got the kettle on.",
        tells: ["Timber first, then iron straps, then stone. People go straight for the stone and wonder why the door's still made of twigs.", "Put a thing up wrong, take it down again. There's no shame in it. The shame's in living with it.", "They don't come down here, you know. Not past the big firs. I couldn't tell you why. I don't ask."] },
    Soul { id: "peg", name: "Peg Larkin", was: "District nurse", near: "the lake path", face: "folk_townswoman", gun: Makarov, knack: Knack::Medic, want: (Cloth, 3),
        hello: "Let me see your hands. Hm. You'll do. I had a bag full of dressings on Monday and three lads with holes in them on Tuesday. Have you got any cloth? Three pieces, clean as you can.",
        joins: "Lovely. I'll boil these. Well, don't just stand there bleeding, you'll need somebody with you who knows which end of a bandage is which.",
        tells: ["Stop the bleeding, then the bone, then the pain. Everybody wants to do it the other way round.", "I did forty years of house calls round here. Mrs Pettifer's cat had better manners than the Garrison.", "If you can still complain about it, it isn't serious."] },
    Soul { id: "dov", name: "Dov Marsh", was: "Stonemason", near: "the north track", face: "scav_worker", gun: Rifle, knack: Knack::Brings(Stone, 15), want: (CannedStew, 1),
        hello: "Shh. Listen. Hear that? That's my stomach. I've been cracking rock since first light on half a biscuit. Find me one tin of stew and I'll crack rock for you instead.",
        joins: "I'm not crying, it's the steam. All right. You want walls? Not planks. Walls. I'll bring the stone.",
        tells: ["See the red in that boulder? That's iron. Hit it on the stripe, not beside it.", "My father built the church at Wrenhollow. Took him nine years. It took them one afternoon.", "A fella with a crowbar gets through timber in half a minute. Stone, he sits down for a rest."] },
    Soul { id: "kit", name: "Kit Amory", was: "Cadet", near: "the old fire road", face: "folk_runner", gun: Pistol, knack: Knack::Lookout, want: (Water, 1),
        hello: "Friend! Friend. Don't shoot. I've been up that tree since yesterday, watching the Row, and I drank the last of my water at breakfast. You haven't got a bottle, have you?",
        joins: "Oh, that's the best thing I've ever tasted. I counted nine of them on Market Row, and I know which windows. I'll spot, you do the other bit.",
        tells: ["There's a bloke on the Row they all step off the pavement for. Long coat. Don't let him see you first.", "I did two years of cadets. Mostly it was marching. Nobody's asked me to march once.", "If the birds go quiet all at once, get down. I learnt that one the hard way."] },
];

/// Where those last ones are: inside the country nobody hostile sets foot in (haven.rs).
pub const ROUND_THE_SHELTER: [(&str, Vec2); 4] = [("jory", Vec2::new(-24.0, 14.0)), ("peg", Vec2::new(36.0, -14.0)), ("dov", Vec2::new(-22.0, -36.0)), ("kit", Vec2::new(-34.0, 50.0))];

/// How you and somebody stand.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bond {
    pub friend: bool,
    /// With you now, and told to wait there.
    pub along: bool,
    pub waits: Option<Vec3>,
    /// The site they're holding for you.
    pub post: Option<String>,
    /// Laid up until then.
    pub laid_up: f32,
    /// The last day they had something for you.
    pub gave: u32,
    /// Out scavenging: which kind, and when they're due (forays.rs).
    pub out: Option<(u8, f32)>,
}

/// Which of `PEOPLE` this is.
#[derive(Component)]
pub struct Folk(pub usize);

/// Can only have so many with you.
const ALONG: usize = 2;

fn along(t: &Ties) -> usize {
    ALONG + (t.lead >= crate::skills::TOP) as usize
}

/// How long somebody who went down stays down for, in days.
fn rest(t: &Ties) -> f32 {
    crate::skills::laid_up(t.lead, 0.8)
}
/// How far off they turn up, and are put away.
const NEAR: f32 = 130.0;
const GONE: f32 = 190.0;

pub fn with_you(t: &Ties, k: Knack) -> bool {
    PEOPLE.iter().any(|p| p.knack == k && t.folk.get(p.id).is_some_and(|b| b.along && b.waits.is_none()))
}

/// Somebody who's with you, to leave somewhere.
pub fn follower(t: &Ties) -> Option<usize> {
    PEOPLE.iter().position(|p| t.folk.get(p.id).is_some_and(|b| b.along))
}

pub fn post(t: &mut Ties, i: usize, site: &str) {
    if let Some(b) = t.folk.get_mut(PEOPLE[i].id) {
        (b.along, b.waits, b.post) = (false, None, Some(site.to_string()));
    }
}

/// One of those you meet first.
pub fn by_the_shelter(id: &str) -> bool {
    ROUND_THE_SHELTER.iter().any(|r| r.0 == id)
}

/// Where they're to be found when they're not with you or holding something.
pub fn home(i: usize) -> Vec2 {
    static AT: std::sync::LazyLock<Vec<Vec2>> = std::sync::LazyLock::new(|| {
        PEOPLE
            .iter()
            .map(|p| {
                if let Some((_, at)) = ROUND_THE_SHELTER.iter().find(|r| r.0 == p.id) {
                    return *at;
                }
                REGION.places.iter().find(|q| q.name == p.near).map_or(Vec2::ZERO, |q| {
                    // Outside it, on the side towards the middle of that country.
                    let to = (REGION.lands[REGION.land_at(q.frame.at)].at - q.frame.at).normalize_or(Vec2::Y);
                    // (Well clear of a farm or a mill: there's usually somebody unpleasant in it.)
                    let off = if matches!(q.kind, PlaceKind::Spot(SpotKind::Farm | SpotKind::Sawmill)) { 45.0 } else { 5.0 };
                    q.frame.at + to * (q.half.length().min(34.0) + off)
                })
            })
            .collect()
    });
    AT[i]
}

pub fn whereabouts(p: &Soul, b: &Bond, now: f32) -> String {
    if !b.friend {
        format!("By {}. Asked you for {}", p.near, wants(p))
    } else if b.laid_up > now {
        "Laid up, hurt. Back on their feet within the day".into()
    } else if b.post.as_deref() == Some(crate::settle::HERE) {
        "Living at your base, and building it".into()
    } else if let Some(s) = &b.post {
        format!("Holding {s}")
    } else if b.waits.is_some() {
        "Waiting where you left them".into()
    } else if b.along {
        "With you".into()
    } else {
        format!("By {}. {}", p.near, p.knack.says())
    }
}

fn wants(p: &Soul) -> String {
    format!("{} x {}", p.want.1, p.want.0.def().name)
}

pub fn picks(t: &Ties, i: usize, inv: &Inventory) -> Vec<(Pick, String, bool)> {
    let p = &PEOPLE[i];
    let b = t.folk.get(p.id).cloned().unwrap_or_default();
    if !b.friend {
        let have = carried(inv, p.want.0);
        return vec![(Pick::Give, format!("Give them {}   (you have {have})", wants(p)), have >= p.want.1), (Pick::Ask, "Ask about them".into(), true)];
    }
    let full = t.folk.values().filter(|b| b.along).count() >= along(t);
    let come = if b.along && b.waits.is_none() {
        (Pick::Wait, "Wait here".into(), true)
    } else if b.along {
        (Pick::Come, "Come on".into(), true)
    } else if full {
        (Pick::Come, format!("Come with me   (you've {} with you already)", along(t)), false)
    } else {
        (Pick::Come, "Come with me".into(), true)
    };
    let here = b.post.as_deref() == Some(crate::settle::HERE);
    let mut out = vec![come, (Pick::Ask, "Talk for a bit".into(), true)];
    if !here {
        let room = crate::settle::living_here(t) < crate::settle::MOST;
        let say = if !crate::settle::ready(t) { "Come and live at my base   (build a bit more of one first)" } else if !room { "Come and live at my base   (it's full)" } else { "Come and live at my base, and help build it" };
        out.push((Pick::Settle, say.into(), room && crate::settle::ready(t)));
    }
    out.extend(crate::forays::asks(&b, inv).into_iter().map(|(k, say, can)| (Pick::Forage(k), say, can)));
    if b.along || b.post.is_some() {
        out.push((Pick::Home, "Head home, I'll find you there".into(), true));
    }
    out
}

/// What the window says: a line over the name, the name, and what they're saying.
pub fn words(t: &Ties, i: usize, said: Option<&str>) -> (String, String, String) {
    let p = &PEOPLE[i];
    let friend = t.folk.get(p.id).is_some_and(|b| b.friend);
    let over = if friend { format!("{}   /   {}", p.was, p.knack.says()) } else { p.was.to_string() };
    let text = said.unwrap_or(if friend { ["Good to see you in one piece.", "There you are. What do you need?", "I was just thinking about you. Nothing bad."][i % 3] } else { p.hello });
    (over.to_uppercase(), p.name.to_uppercase(), format!("\"{text}\""))
}

/// Do what was picked, and what they say to it.
#[allow(clippy::too_many_arguments)]
pub fn choose(t: &mut Ties, i: usize, pick: Pick, inv: &mut Inventory, spill: &mut Vec<Item>, clock: &DayClock, asked: usize, notify: &mut MessageWriter<Notify>, deeds: &mut MessageWriter<Deed>) -> String {
    let p = &PEOPLE[i];
    let b = t.folk.entry(p.id.to_string()).or_default();
    match pick {
        Pick::Give if !b.friend && carried(inv, p.want.0) >= p.want.1 => {
            take(inv, p.want.0, p.want.1, spill);
            (b.friend, b.gave) = (true, clock.day);
            deeds.write(Deed::Befriended);
            notify.write(Notify(format!("{} is with you now. {}", p.name, p.knack.says())));
            // Word gets round among their own.
            let land = crate::factions::of_home(home(i), true);
            if !matches!(land, Side::Garrison | Side::Tide | Side::Chapter) {
                notify.write_batch(t.shift(land, 6.0).map(Notify));
            }
            p.joins.into()
        }
        Pick::Come => {
            (b.along, b.waits, b.post) = (true, None, None);
            "Right behind you.".into()
        }
        Pick::Settle => {
            (b.along, b.waits, b.post) = (false, None, Some(crate::settle::HERE.into()));
            ["A roof and something to do all day? I'll fetch my things.", "I'll make a start on the fence. You can't live with your back to an open field.", "Right. First a gate, then something growing. I'll see you there."][i % 3].into()
        }
        Pick::Forage(k) => {
            let said = crate::forays::send(b, k, inv, spill, clock.now());
            if b.out.is_some() {
                notify.write(Notify(format!("{}: \"{said}\"", p.name)));
            }
            said
        }
        Pick::Wait => "I'll be here.".into(),
        Pick::Home => {
            (b.along, b.waits, b.post) = (false, None, None);
            "You know where I'll be.".into()
        }
        _ => p.tells[asked % 3].into(),
    }
}

pub struct FolkPlugin;

impl Plugin for FolkPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (about, hurt, helps, meet).run_if(resource_exists::<ScavAssets>).run_if(crate::raid::offline));
    }
}

/// Put them out where they ought to be, and away again.
#[allow(clippy::too_many_arguments)]
fn about(
    mut commands: Commands,
    time: Res<Time>,
    mut wait: Local<f32>,
    clock: Res<DayClock>,
    (assets, terrain, colliders): (Res<ScavAssets>, Res<Terrain>, Res<Colliders>),
    (place, server): (crate::menu::Place, Res<AssetServer>),
    ties: Res<Ties>,
    mode: Res<UiMode>,
    driving: Res<crate::drive::Driving>,
    players: Query<(&Transform, &Player), Without<Scav>>,
    mut out: Query<(Entity, &Folk, &mut Scav, &Transform)>,
    mut rng: ResMut<WorldRng>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 || crate::trailer::active() || *mode == UiMode::Menu {
        return;
    }
    *wait = 0.35;
    let Ok((tr, player)) = players.single() else { return };
    let me = tr.translation.xz();
    let now = clock.now();
    for (i, p) in PEOPLE.iter().enumerate() {
        let b = ties.folk.get(p.id).cloned().unwrap_or_default();
        let follows = b.along && b.waits.is_none();
        // Where they should be: nowhere, if they're in the truck with you.
        let at = if b.laid_up > now || b.out.is_some() {
            None
        } else if follows {
            driving.truck.is_none().then_some(me)
        } else if let Some(w) = b.waits {
            Some(w.xz())
        } else if b.post.as_deref() == Some(crate::settle::HERE) {
            ties.base.map(|b| b.0.xz())
        } else if let Some(s) = b.post.as_deref().and_then(site) {
            Some(s.frame.at)
        } else {
            Some(home(i))
        };
        if let Some((e, _, mut s, t)) = out.iter_mut().find(|(_, f, ..)| f.0 == i) {
            if s.dead {
                continue;
            }
            let off = t.translation.xz().distance(me);
            let astray = at.is_none_or(|at| if follows { off > 85.0 } else { t.translation.xz().distance(at) > 60.0 && off > 40.0 });
            if at.is_none() || astray || off > GONE {
                commands.entity(e).despawn();
                continue;
            }
            if s.follows != follows {
                s.follows = follows;
                s.home = t.translation;
            }
            continue;
        }
        let Some(at) = at.filter(|a| a.distance(me) < NEAR) else { continue };
        if !place.stands(at) {
            continue;
        }
        // Behind you, if they're catching up.
        let (at, reach, clear) = if follows { (me - Vec2::new(-player.yaw.sin(), -player.yaw.cos()) * 7.0, 4.0, Vec2::splat(1e6)) } else { (at, 4.0, Vec2::splat(1e6)) };
        // (The middle of a base can be a wall, or a tree nobody's cut down.)
        let Some(at) = [reach, 10.0, 18.0].into_iter().find_map(|r| crate::homes::room(at, r, clear, &terrain, &colliders, &mut rng.0)) else { continue };
        let e = spawn_for(&mut commands, &assets, &terrain, at, at, false, Role::Scav, Side::Yours, Some(server.load(GltfAssetLabel::Scene(0).from_asset(format!("characters/{}.glb", p.face)))), Some(p.gun), &mut rng.0);
        let label = if ties.folk.get(p.id).is_some_and(|b| b.friend) { format!("Talk to {}", p.name) } else { format!("Talk to {} ({})", p.name, p.was.to_lowercase()) };
        let tough = p.knack == Knack::Tough;
        commands.entity(e).insert((Folk(i), Name::new(p.name))).with_child((Transform::from_xyz(0.0, 1.2, 0.0), Visibility::default(), Interactable { kind: Interact::Talk, label, radius: 0.75 }));
        commands.queue(move |w: &mut World| {
            if let Some(mut s) = w.get_mut::<Scav>(e) {
                s.follows = follows;
                s.hp *= if tough { 3.0 } else { 1.7 };
                s.pack = None;
            }
        });
        // One a time.
        return;
    }
}

/// Somebody who goes down is out of it for a day, not for good.
fn hurt(mut commands: Commands, clock: Res<DayClock>, mut ties: ResMut<Ties>, down: Query<(Entity, &Folk, &Scav, Has<Interactable>)>, talk: Query<(Entity, &ChildOf), With<Interactable>>, mut notify: MessageWriter<Notify>) {
    for (e, f, s, search) in &down {
        if !s.dead {
            continue;
        }
        let p = &PEOPLE[f.0];
        if search {
            // Nobody goes through their pockets.
            commands.entity(e).remove::<(Interactable, crate::items::LootBox)>();
            for (c, up) in &talk {
                if up.parent() == e {
                    commands.entity(c).despawn();
                }
            }
            let up = clock.now() + rest(&ties);
            let b = ties.folk.entry(p.id.to_string()).or_default();
            (b.laid_up, b.along, b.waits, b.post) = (up, false, None, None);
            ties.rev += 1;
            notify.write(Notify(format!("{} is down. They'll live, but they're out of it for a day", p.name)));
        } else if ties.folk.get(p.id).is_some_and(|b| b.laid_up - rest(&ties) + 0.02 < clock.now()) {
            commands.entity(e).despawn();
        }
    }
}

/// What the ones with you do for you.
fn helps(time: Res<Time>, clock: Res<DayClock>, mut ties: ResMut<Ties>, mode: Res<UiMode>, mut body: ResMut<crate::health::Body>, vitals: Res<Vitals>, mut inv: ResMut<Inventory>, me: Query<&Transform, With<Player>>, mut notify: MessageWriter<Notify>, mut commands: Commands, mut tick: Local<f32>) {
    *tick += time.delta_secs();
    if *tick < 2.0 || *mode != UiMode::Play {
        return;
    }
    let dt = std::mem::take(&mut *tick).min(3.0);
    if ties.hot <= 0.0 && vitals.health < 98.0 && !body.dead() && with_you(&ties, Knack::Medic) {
        body.mend_all(0.5 * dt);
    }
    // Something for you every day, from whoever's with you.
    let Ok(at) = me.single().map(|t| t.translation) else { return };
    for p in &PEOPLE {
        let Knack::Brings(id, n) = p.knack else { continue };
        let Some(b) = ties.folk.get_mut(p.id).filter(|b| b.friend && b.along && b.waits.is_none() && b.gave < clock.day) else { continue };
        b.gave = clock.day;
        let spill = give(&mut inv, id, n);
        crate::story::drop_spill(&mut commands, at, spill, &mut notify);
        notify.write(Notify(format!("{} has something for you: {n} x {}", p.name, id.def().name)));
    }
}

/// You've met somebody once you've had a word, and one told to wait waits where they are.
fn meet(parley: Res<crate::factions::Parley>, mut ties: ResMut<Ties>, folk: Query<(&Folk, &Transform)>, mut last: Local<Option<usize>>) {
    let who = match parley.with {
        Some(crate::factions::Over::Folk(i)) => Some(i),
        _ => None,
    };
    if who.is_some() && who != *last {
        ties.folk.entry(PEOPLE[who.unwrap()].id.to_string()).or_default();
        ties.rev += 1;
    }
    *last = who;
    if let (Some(i), Some(Pick::Wait)) = (who, parley.chose) {
        if let (Some(t), Some(b)) = (folk.iter().find(|(f, _)| f.0 == i).map(|(_, t)| t.translation), ties.folk.get_mut(PEOPLE[i].id)) {
            b.waits = Some(t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_is_somewhere_of_their_own() {
        for (i, p) in PEOPLE.iter().enumerate() {
            let round_here = ROUND_THE_SHELTER.iter().any(|r| r.0 == p.id);
            assert!(round_here || REGION.places.iter().any(|q| q.name == p.near), "{}: no {}", p.name, p.near);
            assert_eq!(round_here, crate::haven::Haven::default().holds(home(i), 0.0), "{} at {}", p.name, home(i));
            assert!(PEOPLE.iter().take(i).all(|q| q.id != p.id && q.near != p.near && q.name != p.name), "{} twice", p.name);
            assert!(std::path::Path::new(&format!("assets/characters/{}.glb", p.face)).exists(), "{} has no body", p.name);
            assert!(p.gun.magazine().is_some(), "{}'s gun", p.name);
        }
        for l in 0..REGION.lands.len() {
            assert!((0..PEOPLE.len()).filter(|i| REGION.land_at(home(*i)) == l).count() >= 2, "nobody to meet in {}", REGION.lands[l].name);
        }
    }

    #[test]
    fn helping_somebody_makes_a_friend_and_only_two_come_along() {
        let mut t = Ties::default();
        let inv = Inventory::starter_for_run();
        let can = |t: &Ties, i| picks(t, i, &inv)[0].2;
        assert!(!can(&t, 0), "nothing to give them");
        for (i, p) in PEOPLE.iter().take(3).enumerate() {
            t.folk.insert(p.id.into(), Bond { friend: true, ..default() });
            assert_eq!(can(&t, i), i < 2);
            t.folk.get_mut(p.id).unwrap().along = i < 2;
        }
        post(&mut t, 0, "Beacon Hill");
        assert!(can(&t, 2) && t.folk[PEOPLE[0].id].post.is_some());
        assert_eq!(follower(&t), Some(1));
    }

    /// There's ground for each of them to stand on, clear of the road and out of the water.
    #[test]
    fn everybody_has_somewhere_to_stand() {
        let t = Terrain::generate(crate::terrain::SEED);
        for (i, p) in PEOPLE.iter().enumerate() {
            let at = home(i);
            assert!(t.height(at.x, at.y) > t.water_at(at.x, at.y) + 0.1, "{} is in the water at {at}", p.name);
            assert!(REGION.sites_near(at).all(|s| s.plan().is_none() || !s.covers(at, 0.5)), "{} is in a wall at {at}", p.name);
        }
    }
}
