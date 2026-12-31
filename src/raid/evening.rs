//! `HOLDOUT_MONKEY=raid,ann` and `raid,bo`: two games against a real server that spend an evening out
//! of raids, pressing what a player would. Ann trades, builds, does the place up and starts a guild;
//! Bo asks to join, they meet in the hall, one sells the other a watch and goes round to theirs.
//! It says in the log how each step went, and stops with an error at one that never comes right.

use super::*;
use crate::{coop::Friends, desk, inventory_ui::Scrolls};

#[derive(Resource)]
struct Evening {
    ann: bool,
    step: usize,
    since: std::time::Instant,
    beat: std::time::Instant,
    /// What there was of something when a step began.
    had: u32,
    pressed: bool,
}

pub fn plugin(app: &mut App, ann: bool) {
    let now = std::time::Instant::now();
    app.insert_resource(Evening { ann, step: 0, since: now, beat: now, had: 0, pressed: false }).add_systems(First, on_with_it.after(bevy::ecs::message::MessageUpdateSystems));
}

fn on_with_it(
    mut commands: Commands,
    mut e: ResMut<Evening>,
    line: Option<Res<Line>>,
    (mut raids, mut kept, mut menu, mut scrolls): (ResMut<Raids>, ResMut<Kept>, ResMut<Menu>, ResMut<Scrolls>),
    (inv, friends): (Res<Inventory>, Res<Friends>),
    mut you: Query<(&mut Player, &mut Transform)>,
    mut end: MessageWriter<AppExit>,
) {
    let step = std::time::Duration::from_secs_f32(1.0 / 60.0);
    std::thread::sleep(step.saturating_sub(e.beat.elapsed()));
    e.beat = std::time::Instant::now();
    let Ok((_, tr)) = you.single_mut() else { return };
    let (t, line) = (e.since.elapsed().as_secs_f32(), line.as_deref());
    let notes = raids.stash.as_ref().map_or(0, |s| s.count(ItemId::Cash)) + inv.count(ItemId::Cash);
    let here = |name: &str| friends.standing().iter().any(|(n, at)| *n == name && at.is_some_and(|a| a.distance(tr.translation) < 60.0));
    let first = !std::mem::replace(&mut e.pressed, true);
    let raids = &mut *raids;
    let guild = |raids: &mut Raids, scrolls: &mut Scrolls, t: guild_page::Tap, f: &dyn Fn(&mut guild_page::Open)| {
        let mut o = raids.board.take().unwrap_or(guild_page::Open::at(guild_page::Tab::People));
        f(&mut o);
        raids.board = Some(o);
        guild_page::pressed(t, line, raids, scrolls);
    };
    use hideout_page::Press;
    // What it is, and whether it's come right yet.
    let (what, done) = match (e.ann, e.step) {
        (_, 0) => {
            if raids.link == Link::None && t > 2.0 {
                dial(&mut commands, raids, &mut kept, &inv);
                menu.go(Screen::Online);
            }
            ("got through", raids.stash.is_some())
        }
        (true, 1) => {
            if first {
                e.had = notes;
                for p in [Press::Stall(0), Press::Desk(desk::Tap::Ware(0)), Press::Desk(desk::Tap::Go)] {
                    hideout_page::pressed(p, line, raids, &inv, &mut scrolls);
                }
            }
            ("bought something from Mara", raids.deals.bought.len() == 1 && notes < e.had)
        }
        (true, 2) => {
            if first {
                e.had = notes;
                let uid = raids.stash.as_ref().and_then(|s| s.items.iter().find(|p| p.item.id == ItemId::Medkit)).map_or(0, |p| p.item.uid);
                for p in [Press::Desk(desk::Tap::Selling(true)), Press::Desk(desk::Tap::Mine(uid)), Press::Desk(desk::Tap::Go)] {
                    hideout_page::pressed(p, line, raids, &inv, &mut scrolls);
                }
            }
            ("sold her a medkit", notes > e.had)
        }
        (true, 3) => {
            if first {
                hideout_page::pressed(Press::Do(hideout::Work::Build(hideout::Spot::Generator)), line, raids, &inv, &mut scrolls);
            }
            let h = &raids.hide;
            ("started on a generator", h.level(hideout::Spot::Generator) > 0 || h.rising.iter().any(|r| r.0 == hideout::Spot::Generator))
        }
        (true, 4) => {
            if first {
                raids.doing_up = Some(decor_page::Open::at(decor_page::Tab::Side(decor::Side::Walls), 0));
                let c = decor::Change::Paint { room: 0, side: decor::Side::Walls, nth: 4 };
                decor_page::pressed(decor_page::Tap::Do(c), line, raids, &inv, &mut scrolls);
            }
            ("painted the walls", raids.hide.decor.bought.contains(&(decor::Side::Walls, 4)))
        }
        (true, 5) => {
            if first {
                (raids.at, raids.doing_up) = (None, None);
                guild(raids, &mut scrolls, guild_page::Tap::Found, &|o| (o.name, o.tag) = ("Kestrel Row".into(), "KRW".into()));
            }
            ("started a guild", raids.circle.guild.is_some())
        }
        (true, 6) => {
            if raids.circle.guild.as_ref().is_some_and(|g| !g.asking.is_empty()) && t > 1.0 && first {
                guild(raids, &mut scrolls, guild_page::Tap::Let(0, true), &|_| {});
            } else if raids.circle.guild.as_ref().is_some_and(|g| g.asking.is_empty()) {
                e.pressed = false;
            }
            ("let somebody in", raids.circle.guild.as_ref().is_some_and(|g| g.who.len() == 2))
        }
        (false, 1) => {
            if t % 3.0 < 0.03 && raids.circle.knocked.is_none() {
                guild(raids, &mut scrolls, guild_page::Tap::Knock, &|o| o.who = "krw".into());
            }
            ("been let into a guild", raids.circle.guild.is_some())
        }
        (true, 7) | (false, 2) => {
            if first {
                guild(raids, &mut scrolls, guild_page::Tap::Hall, &|_| {});
            }
            ("met the other one in the hall", raids.place == guild::Where::Hall && here(if e.ann { "Bo" } else { "Ann" }))
        }
        (true, 8) => {
            // (Give them time to have seen you too.)
            if first && t > 3.0 {
                e.had = notes;
                let uid = raids.stash.as_ref().and_then(|s| s.items.iter().find(|p| p.item.id == ItemId::GoldWatch)).map_or(0, |p| p.item.uid);
                if let Some(l) = line {
                    ask(l, &Ask::Flea(flea::Flea::Put(uid, ItemId::GoldWatch.value())));
                }
            } else if t <= 3.0 {
                e.pressed = false;
            }
            ("put a watch up on the market", raids.flea.mine.len() == 1 || raids.cover.parcels.len() == 1)
        }
        (false, 3) => {
            if t % 2.0 < 0.03
                && let Some(l) = line
            {
                let theirs = raids.flea.lots.iter().find(|l| l.who == "Ann").map(|l| l.n);
                ask(l, &Ask::Flea(match theirs {
                    Some(n) => flea::Flea::Buy(n, 1),
                    None => flea::Flea::Look(flea::Search { id: Some(ItemId::GoldWatch), ..default() }),
                }));
            }
            ("bought the watch", raids.stash.as_ref().is_some_and(|s| s.items.iter().filter(|p| p.item.id == ItemId::GoldWatch).count() == 2))
        }
        (true, 9) => ("been paid for it", raids.cover.parcels.iter().any(|p| p.items.iter().any(|i| i.id == ItemId::Cash))),
        (true, 10) => {
            if first && t > 3.0 {
                raids.knocking = Some("Bo".into());
                (raids.walking, raids.board, raids.stand.up) = (true, None, false);
            } else if t <= 3.0 {
                e.pressed = false;
            }
            ("gone round to Bo's, and Bo's there", raids.place == guild::Where::Of("Bo".into()) && raids.theirs.is_some() && here("Bo"))
        }
        (false, 4) => {
            if first {
                (raids.place, raids.board, raids.stand.up) = (guild::Where::Home, None, false);
                lair::walk_in(raids);
            }
            ("had Ann come round", raids.place == guild::Where::Home && raids.visited && here("Ann"))
        }
        (true, 11) | (false, 5) => ("stood about together", t > 4.0 && here(if e.ann { "Bo" } else { "Ann" })),
        _ => {
            info!("EVENING done");
            end.write(AppExit::Success);
            return;
        }
    };
    let who = if e.ann { "Ann" } else { "Bo" };
    if done {
        info!("EVENING {who} has {what}, after {t:.1} s. Said: {:?}", raids.said);
        (e.step, e.since, e.pressed, raids.said) = (e.step + 1, std::time::Instant::now(), false, None);
    } else if t > 150.0 || matches!(raids.link, Link::Down(_)) {
        error!("EVENING {who} hasn't {what}. Said: {:?}, line {:?}, at {:?}, walking {}, them {:?}", raids.said, raids.link, raids.place, raids.walking, friends.standing());
        end.write(AppExit::error());
    }
}
