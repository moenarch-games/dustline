//! The panels: stores, professions, needs, what is selected and what can be done with it, what
//! can be built, everybody in a list, the news and the map. Laid out anew every frame from the
//! match; a click on it is a [`Button`] for [`crate::game`].

mod choosing;
mod matching;
mod parts;
mod setup;
mod standing;
mod tables;

use crate::menu::Menu;
use crate::settings::{Setting, Settings};
use crate::stage::{banner, good_color};
use crate::ui::{Item, advance};
use dustline_sim::land::LandSize;
use dustline_sim::people::Place;
use dustline_sim::{
    BaseId, BuildingId, BuildingKind, Clan, DepositId, Difficulty, FogOfWar, Known, Person,
    PersonId, Profession, Refusal, Resource, Sex, Target, TribeId, Unit, VehicleId, VehicleKind,
    World,
};
use render_engine::glam::{Vec2, Vec3, Vec4};

/// The order of the list of people.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Trouble,
    Name,
    Trade,
    Morale,
}

/// What a click does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    /// The panel itself: the click goes no further.
    Panel,
    Base(BaseId),
    /// Open or close the list of who could learn it.
    Choose(Choice),
    Introduce(PersonId, PersonId),
    Teach(PersonId, Profession),
    /// Whether children should come now.
    Children(bool),
    /// Whether our people spare who does not fight.
    Quarter(bool),
    /// Keep the unwilling among the selected in the camp, or let them out.
    Keep(bool),
    /// Let those of the selected go who might run anyway.
    LetGo,
    /// Burn one of our camps down, and let go who was taken with it.
    Burn(BaseId, bool),
    /// Put plates on the selected who fight.
    Plate,
    /// Teach everybody selected.
    Train(Profession),
    SelectTrade(Profession),
    NextIdle,
    Pick(PersonId),
    Build(BuildingKind),
    Make(BuildingId, VehicleKind),
    Demolish(BuildingId),
    Focus(BaseId, Option<Resource>),
    Hold,
    FallBack,
    Release,
    Escort,
    /// Let the trucks fetch from the site.
    Haul(u32),
    Found,
    Unload(VehicleId),
    Pause,
    Speed(u8),
    People,
    Sort(Sort),
    Help,
    Step(Setting, i8),
    Restart,
    /// Leave the match and set another up.
    ToMenu,
    /// Go on watching when the player's tribe is no more.
    Watch,
    Land(LandSize),
    MoreRivals,
    FewerRivals,
    Skill(u8, Difficulty),
    /// Whom the player leads, and the next people for an enemy.
    Lead(Clan),
    Against(u8),
    Fog(FogOfWar),
    NewSeed,
    Begin,
    Continue,
    Visit(Vec2),
    /// The map, from its corner and with its side.
    Map(Vec2, f32),
}

#[derive(Clone, Copy, Debug)]
struct Region {
    from: Vec2,
    to: Vec2,
    button: Button,
}

/// Something that was selected and is no unit of the player's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Building(BuildingId),
    Deposit(DepositId),
    Enemy(Unit),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    pub units: Vec<Unit>,
    pub thing: Option<Thing>,
}

impl Selection {
    pub fn people(&self) -> impl Iterator<Item = PersonId> + '_ {
        self.units.iter().filter_map(|unit| match unit {
            Unit::Person(id) => Some(*id),
            Unit::Vehicle(_) => None,
        })
    }

    pub fn vehicles(&self) -> impl Iterator<Item = VehicleId> + '_ {
        self.units.iter().filter_map(|unit| match unit {
            Unit::Vehicle(id) => Some(*id),
            Unit::Person(_) => None,
        })
    }
}

/// A line of news.
#[derive(Clone, Debug)]
pub struct News {
    pub text: String,
    pub bad: bool,
    /// Seconds since it came.
    pub age: f32,
    pub at: Option<Vec2>,
}

/// A bar over somebody's head, in frame pixels.
#[derive(Clone, Copy, Debug)]
pub struct Bar {
    pub at: Vec2,
    pub share: f32,
    pub wide: f32,
    pub color: Vec4,
}

/// What the panels show beside the match itself.
pub struct Shown<'a> {
    pub world: &'a World,
    pub us: TribeId,
    pub base: BaseId,
    pub selection: &'a Selection,
    pub pointer: Vec2,
    pub paused: bool,
    pub speed: u8,
    /// How much of every good the base won or lost in the last minute.
    pub trend: [f32; 4],
    pub news: &'a [News],
    pub people_open: bool,
    /// The profession somebody is being chosen for.
    pub choosing: Option<Choice>,
    pub help_open: bool,
    pub sort: Sort,
    pub scroll: usize,
    /// What the next click on the land does, if anything special.
    pub mode: Option<&'a str>,
    pub settings: &'a Settings,
    pub bars: &'a [Bar],
    /// The frame's corners on the land.
    pub sight: [Option<Vec2>; 4],
    /// The rectangle being drawn around units.
    pub frame: Option<(Vec2, Vec2)>,
    pub refusal: Option<Refusal>,
    /// The screen before a match, which is then all there is.
    pub menu: Option<&'a Menu>,
    /// Whether the player saw that the tribe is no more and goes on watching.
    pub watching: bool,
}

#[derive(Default)]
pub struct Hud {
    items: Vec<Item>,
    regions: Vec<Region>,
    /// What the thing under the pointer is for, and the rectangle it takes.
    tip: Option<(Vec2, Vec2, Vec<String>)>,
    scale: f32,
    pointer: Vec2,
    /// The part of the frame left open for the land behind the panels, if not all of it is.
    window: Option<(Vec2, Vec2)>,
}

const INK: Vec4 = Vec4::new(0.88, 0.85, 0.78, 1.0);
const FADED: Vec4 = Vec4::new(0.44, 0.41, 0.36, 1.0);
const PANEL: Vec4 = Vec4::new(0.012, 0.012, 0.013, 0.84);
const RAISED: Vec4 = Vec4::new(0.075, 0.072, 0.068, 0.96);
const LIT: Vec4 = Vec4::new(0.17, 0.155, 0.13, 0.98);
const TROUGH: Vec4 = Vec4::new(0.10, 0.095, 0.09, 1.0);
const GOLD: Vec4 = Vec4::new(0.95, 0.62, 0.14, 1.0);
const GOOD: Vec4 = Vec4::new(0.22, 0.62, 0.20, 1.0);
const BAD: Vec4 = Vec4::new(0.90, 0.10, 0.05, 1.0);

const WOMEN: Vec4 = Vec4::new(0.90, 0.38, 0.42, 1.0);
const MEN: Vec4 = Vec4::new(0.32, 0.56, 0.86, 1.0);

#[derive(Clone, Copy)]
enum Side {
    Left,
    Middle,
    Right,
}

/// Green for well, gold for so-so, red for badly.
fn mood(share: f32) -> Vec4 {
    if share > 0.55 {
        GOOD
    } else if share > 0.28 {
        GOLD
    } else {
        BAD
    }
}

/// A letter for somebody's sex, a small one for a child's, and its colour.
pub fn sex_mark(person: &Person) -> (&'static str, Vec4) {
    match (person.sex, person.is_grown()) {
        (Sex::Woman, true) => ("W", WOMEN),
        (Sex::Man, true) => ("M", MEN),
        (Sex::Woman, false) => ("g", WOMEN),
        (Sex::Man, false) => ("b", MEN),
    }
}

/// What the player is choosing somebody for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Trade(Profession),
    /// A partner for them.
    Partner(PersonId),
}

/// How well somebody's needs are met, each from 0 to 1.
pub fn needs(person: &Person) -> [(&'static str, f32); 5] {
    let met = |need: f32| (1.0 - need).clamp(0.0, 1.0);
    [
        ("Food", met(person.hunger)),
        ("Water", met(person.thirst)),
        ("Rest", met(person.fatigue)),
        ("Health", person.health / 100.0),
        ("Morale", person.morale),
    ]
}

/// The side of the map in layout pixels.
const MAP: f32 = 196.0;
const EDGE: f32 = 10.0;

impl Hud {
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn window(&self) -> Option<(Vec2, Vec2)> {
        self.window
    }

    /// The button under `at`, topmost first.
    pub fn button(&self, at: Vec2) -> Option<Button> {
        let hit = |r: &&Region| at.cmpge(r.from).all() && at.cmplt(r.to).all();
        self.regions.iter().rev().find(hit).map(|r| r.button)
    }

    /// Lays the panels out in a frame of `size` pixels whose layout pixel is `density` of them.
    /// Where the buttons are, by name, for the checks of the page.
    pub fn places(&self) -> std::collections::BTreeMap<String, [f32; 2]> {
        let middle = |r: &Region| ((r.from + r.to) / 2.0).to_array();
        let keys = self.regions.iter().filter(|r| r.button != Button::Panel);
        keys.map(|r| (format!("{:?}", r.button), middle(r)))
            .collect()
    }

    pub fn lay_out(&mut self, shown: &Shown, size: Vec2, density: f32) {
        self.items.clear();
        self.regions.clear();
        self.tip = None;
        self.window = None;
        self.pointer = shown.pointer;
        // The layout is made for 1280×720 and shrinks on a small screen, down to what can be read.
        let room = (size.x / density / 1280.0).min(size.y / density / 720.0);
        let wanted = density * room.clamp(0.55, 1.25);
        // Whatever the player asks for, the panels stay beside each other.
        let most = (size.x / 1190.0).min(size.y / 660.0);
        self.scale = (wanted * shown.settings.share(Setting::HudSize)).min(most.max(0.4));
        if let Some(menu) = shown.menu {
            self.setup(shown, menu, size);
            self.show_tip(size);
            return;
        }
        for bar in shown.bars {
            let wide = Vec2::new(bar.wide, 4.0) * self.scale;
            let at = (bar.at - wide / 2.0).round();
            self.rect(
                at - Vec2::ONE,
                wide + Vec2::splat(2.0),
                0.0,
                Vec4::new(0.0, 0.0, 0.0, 0.7),
            );
            self.rect(at, wide * Vec2::new(bar.share, 1.0), 0.0, bar.color);
        }
        if let Some((from, to)) = shown.frame {
            let (from, to) = (from.min(to), from.max(to));
            self.rect(from, to - from, 0.0, Vec4::new(0.2, 0.9, 1.0, 0.13));
            self.outline(from, to - from, Vec4::new(0.35, 0.95, 1.0, 0.9));
        }
        self.stores(shown, size);
        self.clock(shown, size);
        self.tribe(shown);
        self.builder(shown, size);
        self.selected(shown, size);
        self.map(shown, size);
        let below = self.standings(shown, size);
        self.news(shown, size, below);
        self.advice(shown, size);
        match shown.choosing {
            Some(Choice::Trade(trade)) => self.choosing(shown, trade),
            Some(Choice::Partner(who)) => self.matching(shown, who),
            None => {}
        }
        if shown.people_open {
            self.everybody(shown, size);
        }
        let lost = shown.world.tribes[shown.us.index()].defeat.is_some();
        if shown.world.is_over() || lost && !shown.watching {
            self.ending(shown, size);
        }
        if shown.help_open {
            self.help(shown, size);
        }
        self.show_tip(size);
    }

    /// The store of the base, and the other bases.
    fn stores(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        let world = shown.world;
        let base = &world.bases[shown.base.index()];
        let cell = Vec2::new(148.0, 48.0) * s;
        let bases: Vec<BaseId> = world.bases_of(shown.us).map(|b| b.id).collect();
        let at = Vec2::new(((size.x - cell.x * 4.0) / 2.0).round(), EDGE * s);
        self.panel(at, Vec2::new(cell.x * 4.0 + 8.0 * s, cell.y));
        let capacity = world.capacity(shown.base);
        for (i, good) in Resource::ALL.into_iter().enumerate() {
            let at = at + Vec2::new(cell.x * i as f32 + 10.0 * s, 0.0);
            let color = (good_color(good) * 1.25).min(Vec3::ONE).extend(1.0);
            let chip = Vec2::new(9.0, 30.0) * s;
            self.rect(at + Vec2::new(0.0, 9.0 * s), chip, 2.0, color);
            let name = good.name().to_uppercase();
            self.text(
                &name,
                at + Vec2::new(17.0, 15.0) * s,
                12.0,
                FADED,
                Side::Left,
            );
            let amount = base.stock[good];
            let few = match good {
                Resource::Water | Resource::Food => amount < 20.0,
                _ => amount < 5.0,
            };
            let text = format!("{amount:.0}");
            let ink = if few { BAD } else { INK };
            let place = at + Vec2::new(17.0, 34.0) * s;
            self.text(&text, place, 20.0, ink, Side::Left);
            let room = format!("/{capacity:.0}");
            let beside = place + Vec2::X * (advance(&text, (20.0 * s).round()) + 5.0 * s);
            self.text(&room, beside, 12.0, FADED, Side::Left);
            let trend = shown.trend[i];
            if trend.abs() >= 1.0 {
                let text = format!("{trend:+.0}/min").replace('-', "−");
                let ink = if trend < 0.0 { GOLD } else { GOOD };
                let place = at + Vec2::new(cell.x - 18.0 * s, 15.0 * s);
                self.text(&text, place, 12.0, ink, Side::Right);
            }
            let tip = match good {
                Resource::Water => {
                    "Everybody drinks it and greenhouses need it. Condensers draw it from the air."
                }
                Resource::Food => "Everybody eats it. Farmers grow it in greenhouses.",
                Resource::Fuel => "Vehicles burn it. It is not made, only found.",
                Resource::Scrap => "Buildings, vehicles and retraining cost it.",
            };
            let dry = format!(
                "The air has dried out: condensers draw {:.0} % of what they did.",
                100.0 * world.humidity()
            );
            if good == Resource::Water && world.humidity() < 1.0 {
                self.hint(at, cell, &[tip, &dry]);
            } else {
                self.hint(at, cell, &[tip]);
            }
        }
        if bases.len() > 1 {
            let tab = Vec2::new(104.0, 24.0) * s;
            for (i, id) in bases.into_iter().enumerate() {
                let at = at + Vec2::new(i as f32 * (tab.x + 5.0 * s), cell.y + 5.0 * s);
                let label = format!("Base {}", i + 1);
                self.push(&label, at, tab, id == shown.base, true, Button::Base(id));
            }
        }
    }

    fn clock(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        let key = Vec2::new(38.0, 28.0) * s;
        let wide = 5.0 * (key.x + 4.0 * s) + 72.0 * s;
        let mut at = Vec2::new(size.x - wide - EDGE * s, EDGE * s);
        self.panel(at, Vec2::new(wide, 40.0 * s));
        let seconds = shown.world.seconds() as u32;
        let time = format!("{}:{:02}", seconds / 60, seconds % 60);
        self.text(
            &time,
            at + Vec2::new(34.0, 20.0) * s,
            16.0,
            INK,
            Side::Middle,
        );
        at += Vec2::new(68.0, 6.0) * s;
        self.push("II", at, key, shown.paused, true, Button::Pause);
        self.hint(
            at,
            key,
            &["Pause (Space). Orders can be given while it stands still."],
        );
        for speed in [1, 2, 4] {
            at.x += key.x + 4.0 * s;
            let on = !shown.paused && shown.speed == speed;
            self.push(
                &format!("{speed}×"),
                at,
                key,
                on,
                true,
                Button::Speed(speed),
            );
        }
        at.x += key.x + 4.0 * s;
        self.push("?", at, key, shown.help_open, true, Button::Help);
        self.hint(at, key, &["Help and options (H)"]);
    }

    /// Who the tribe is and how its people are.
    fn tribe(&mut self, shown: &Shown) {
        let s = self.scale;
        let world = shown.world;
        let (wide, row) = (262.0 * s, 20.0 * s);
        let at = Vec2::splat(EDGE * s);
        let people: Vec<&Person> = world.residents(shown.base).collect();
        let count = people.len();
        self.panel(at, Vec2::new(wide, 451.0 * s));
        let left = at.x + 12.0 * s;
        let right = at.x + wide - 10.0 * s;
        let mut y = at.y + 17.0 * s;
        let clan = world.clan(shown.us);
        let color = banner(clan);
        let name = clan.name().to_uppercase();
        self.text(&name, Vec2::new(left, y), 16.0, color, Side::Left);
        let lore = clan.lore();
        let title = Vec2::new(at.x, at.y + 4.0 * s);
        self.hint(
            title,
            Vec2::new(150.0, 26.0) * s,
            &[
                lore.idea,
                lore.strength[0],
                lore.strength[1],
                lore.price[0],
                lore.price[1],
                lore.custom,
            ],
        );
        let button = Vec2::new(86.0, 24.0) * s;
        let place = Vec2::new(right - button.x, y - button.y / 2.0);
        self.push(
            "People",
            place,
            button,
            shown.people_open,
            true,
            Button::People,
        );
        self.hint(
            place,
            button,
            &["Everybody by name, with needs and troubles (P)"],
        );
        y += 25.0 * s;
        let beds = world.beds(shown.base);
        let of = |sex| {
            people
                .iter()
                .filter(|p| p.sex == sex && p.is_grown())
                .count()
        };
        let young = people.iter().filter(|p| !p.is_grown()).count();
        let counts = [
            (of(Sex::Woman), "women", WOMEN),
            (of(Sex::Man), "men", MEN),
            (young, if young == 1 { "child" } else { "children" }, INK),
        ]
        .map(|(number, what, ink)| (format!("{number} {what}"), ink));
        let places = format!("{beds} beds");
        // A large tribe's line is written smaller.
        let wide_at = |size: f32| {
            let texts = counts.iter().map(|(text, _)| text).chain([&places]);
            let texts = texts.map(|text| advance(text, (size * s).round()));
            texts.sum::<f32>() + 30.0 * s
        };
        let fits = |size: &f32| wide_at(*size) <= right - left;
        let size = [14.0, 13.0, 12.0, 11.0].into_iter().find(fits);
        let size = size.unwrap_or(10.0);
        let mut x = left;
        for (text, ink) in &counts {
            self.text(text, Vec2::new(x, y), size, *ink, Side::Left);
            x += advance(text, (size * s).round()) + 10.0 * s;
        }
        let ink = if beds < world.sleepers(shown.base) {
            GOLD
        } else {
            FADED
        };
        self.text(&places, Vec2::new(right, y), size, ink, Side::Right);
        y += 22.0 * s;
        self.births(shown, &people, Vec2::new(at.x, y), wide);
        y += 21.0 * s;
        for trade in Profession::ALL {
            self.trade_row(
                shown,
                &people,
                trade,
                Vec2::new(at.x, y),
                Vec2::new(wide, row),
            );
            y += row;
        }
        y += 12.0 * s;
        // The average of each need, and how many suffer from it.
        for need in 0..5 {
            let mean = people.iter().map(|p| needs(p)[need].1).sum::<f32>() / count.max(1) as f32;
            let bad = people.iter().filter(|p| needs(p)[need].1 < 0.12).count();
            let name = needs(people.first().copied().unwrap_or(&world.people[0]))[need].0;
            self.text(name, Vec2::new(left, y), 13.0, FADED, Side::Left);
            let trough = Vec2::new(left + 52.0 * s, y - 4.0 * s);
            self.bar(trough, Vec2::new(112.0, 8.0) * s, mean, mood(mean));
            if bad > 0 {
                let words = ["hungry", "thirsty", "tired", "dying", "leaving"][need];
                let text = format!("{bad} {words}");
                self.text(&text, Vec2::new(right, y), 13.0, BAD, Side::Right);
            }
            y += 19.0 * s;
        }
        y += 6.0 * s;
        self.idlers(&people, Vec2::new(at.x, y), wide);
    }

    /// Whether the tribe goes on: who expects a child, what keeps others from it, and the key that
    /// asks them to wait.
    fn births(&mut self, shown: &Shown, people: &[&Person], at: Vec2, wide: f32) {
        let s = self.scale;
        let tribe = &shown.world.tribes[shown.us.index()];
        let expecting = people.iter().filter(|p| p.carrying.is_some()).count();
        let why = shown.world.hindrance(shown.base);
        let census = shown.world.census(shown.us);
        let (text, ink) = match why {
            _ if !census.has_future() => {
                let left = (dustline_sim::family::FADING - tribe.fading).max(0.0);
                (format!("NO FUTURE: {left:.0} s left"), BAD)
            }
            None => (format!("{expecting} expecting, more to come"), GOOD),
            Some(why) => (format!("{expecting} expecting; {why}"), GOLD),
        };
        let key = Vec2::new(46.0, 21.0) * s;
        let place = at + Vec2::new(wide - key.x - 10.0 * s, -key.y / 2.0);
        let text = self.fitted(&text, 13.0, place.x - at.x - 18.0 * s);
        let from = Vec2::new(at.x + 12.0 * s, at.y);
        self.text(&text, from, 13.0, ink, Side::Left);
        let on = tribe.welcomes_children;
        let label = if on { "wait" } else { "go on" };
        self.push(label, place, key, false, true, Button::Children(!on));
        let what = if on {
            "Ask the couples to wait with children: fewer mouths now, fewer hands later."
        } else {
            "Let children come again."
        };
        self.hint(place, key, &[what]);
        let grown = people
            .iter()
            .filter(|p| !p.is_grown())
            .map(|p| (dustline_sim::family::GROWN - p.years) * dustline_sim::family::YEAR)
            .map(|left| left * shown.world.ways(shown.us).childhood);
        let next = grown.fold(f32::INFINITY, f32::min);
        let next = if next.is_finite() {
            format!("The next child is grown in {next:.0} s.")
        } else {
            "There are no children yet.".to_owned()
        };
        let state = why.map_or(
            "Nothing keeps couples from having children.".to_owned(),
            |why| format!("No child is conceived now: {why}."),
        );
        let couples = format!("{} couples, {} born so far.", census.couples, tribe.born);
        self.hint(
            Vec2::new(at.x, at.y - 10.0 * s),
            Vec2::new(wide - key.x - 12.0 * s, 20.0 * s),
            &[
                &state,
                &couples,
                &next,
                "Children come to couples at home with food, water, a free bed, peace and good morale.",
                "Without a woman and a man, girl or boy, the tribe has no future and ends.",
            ],
        );
    }

    fn trade_row(
        &mut self,
        shown: &Shown,
        people: &[&Person],
        trade: Profession,
        at: Vec2,
        size: Vec2,
    ) {
        let s = self.scale;
        let here = people
            .iter()
            .filter(|p| p.is_grown() && p.profession == trade && p.training.is_none());
        let here = here.count();
        let learning = people
            .iter()
            .filter(|p| p.training.is_some_and(|t| t.to == trade))
            .count();
        let middle = at.y + size.y / 2.0;
        let row = Vec2::new(size.x - 40.0 * s, size.y - 3.0 * s);
        if self.is_over(at, row) {
            self.rect(at + Vec2::X * 6.0 * s, row, 4.0, LIT);
        }
        self.click(at, row, Button::SelectTrade(trade));
        let name = if trade == Profession::Hand {
            "No profession"
        } else {
            trade.name()
        };
        self.text(
            name,
            Vec2::new(at.x + 12.0 * s, middle),
            14.0,
            INK,
            Side::Left,
        );
        let number = Vec2::new(at.x + 150.0 * s, middle);
        self.text(&here.to_string(), number, 15.0, INK, Side::Right);
        let base = &shown.world.bases[shown.base.index()];
        let cared = match trade {
            Profession::Nurse if people.iter().any(|p| !p.is_grown()) => {
                Some((base.reared.abs(), "reared"))
            }
            _ => None,
        };
        if learning > 0 {
            let text = format!("+{learning} learning");
            self.text(&text, number + Vec2::X * 8.0 * s, 12.0, GOLD, Side::Left);
        } else if let Some((share, what)) = cared {
            let ink = if share < 0.7 { GOLD } else { FADED };
            let text = format!("{:.0}% {what}", share * 100.0);
            self.text(&text, number + Vec2::X * 8.0 * s, 11.0, ink, Side::Left);
        }
        let holds = crate::words::holds(trade);
        self.hint(
            at,
            row,
            &[trade.purpose(), holds, "Click to select them all."],
        );
        if trade != Profession::Hand {
            let key = Vec2::splat(18.0 * s);
            let place = Vec2::new(at.x + size.x - key.x - 10.0 * s, at.y + 1.0 * s);
            let on = shown.choosing == Some(Choice::Trade(trade));
            self.push(
                "+",
                place,
                key,
                on,
                true,
                Button::Choose(Choice::Trade(trade)),
            );
            let clan = shown.world.clan(shown.us);
            let terms = dustline_sim::people::terms(Profession::Hand, 0.0, trade);
            let gear = if terms.scrap > 0.0 {
                format!(" and {:.0} scrap for the rifle", terms.scrap)
            } else {
                String::new()
            };
            let cost = format!(
                "Choose who learns it: {:.0} s for a first one{gear}",
                terms.seconds * clan.ways().schooling
            );
            let mut lines = vec![
                cost.as_str(),
                "Changing the profession later is slow and expensive.",
            ];
            lines.extend(crate::words::lesson(clan, trade));
            lines.push(crate::words::holds(trade));
            self.hint(place, key, &lines);
        }
    }

    fn idlers(&mut self, people: &[&Person], at: Vec2, wide: f32) {
        let s = self.scale;
        let idle: Vec<&&Person> = people.iter().filter(|p| is_idle(p)).collect();
        let place = Vec2::new(at.x + 12.0 * s, at.y + 4.0 * s);
        if idle.is_empty() {
            self.text(
                "Everybody has something to do",
                place,
                13.0,
                FADED,
                Side::Left,
            );
            return;
        }
        // The most common reason.
        let mut reasons: Vec<(usize, String)> = Vec::new();
        for person in &idle {
            let why = person
                .lack
                .map_or("no work".into(), |lack| lack.to_string());
            match reasons.iter_mut().find(|(_, known)| *known == why) {
                Some((count, _)) => *count += 1,
                None => reasons.push((1, why)),
            }
        }
        reasons.sort_by_key(|reason| std::cmp::Reverse(reason.0));
        let row = Vec2::new(wide, 34.0 * s);
        let from = Vec2::new(at.x, at.y - 6.0 * s);
        if self.is_over(from, row) {
            self.rect(from + Vec2::X * 6.0 * s, row - Vec2::X * 12.0 * s, 4.0, LIT);
        }
        self.click(from, row, Button::NextIdle);
        let text = format!("{} without their work (I):", idle.len());
        self.text(&text, place, 13.0, GOLD, Side::Left);
        let why = self.fitted(&reasons[0].1, 13.0, wide - 24.0 * s);
        self.text(&why, place + Vec2::Y * 17.0 * s, 13.0, INK, Side::Left);
        let lines: Vec<String> = reasons
            .iter()
            .map(|(n, why)| format!("{n}: {why}"))
            .collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        self.hint(from, row, &lines);
    }

    fn builder(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        let gap = 5.0 * s;
        let wide = 417.0 * s;
        let all: Vec<BuildingKind> = shown.world.buildings_for(shown.us).collect();
        // Who lives with other peoples can build more.
        let rows = if all.len() > 12 { 3 } else { 2 };
        let columns = all.len().div_ceil(rows);
        let across = (wide - gap * (columns + 1) as f32) / columns as f32;
        let key = Vec2::new(across, 42.0 * s);
        let high = rows as f32 * (key.y + gap) + gap + 20.0 * s;
        let at = Vec2::new(EDGE * s, size.y - high - EDGE * s);
        self.panel(at, Vec2::new(wide, high));
        self.text(
            "BUILD",
            at + Vec2::new(10.0, 13.0) * s,
            13.0,
            FADED,
            Side::Left,
        );
        let stock = shown.world.bases[shown.base.index()].stock;
        for (i, kind) in all.into_iter().enumerate() {
            let spec = kind.spec();
            let (column, row) = ((i % columns) as f32, (i / columns) as f32);
            let place =
                at + Vec2::new(gap + column * (key.x + gap), 22.0 * s + row * (key.y + gap));
            let may = shown.world.may_build(shown.us, kind).is_ok();
            let enough = may && stock[Resource::Scrap] >= spec.scrap;
            self.push("", place, key, false, enough, Button::Build(kind));
            let ink = if enough { INK } else { FADED };
            let middle = place + Vec2::new(key.x / 2.0, 14.0 * s);
            let small = |size: &f32| advance(spec.name, (size * s).round()) < key.x - 6.0 * s;
            let sizes = [14.0, 13.0, 12.0, 11.0, 10.0];
            let size = sizes.into_iter().find(small).unwrap_or(9.0);
            self.text(spec.name, middle, size, ink, Side::Middle);
            let owner = kind.owner();
            if let Some(clan) = owner {
                self.outline(place, key, banner(clan));
            }
            let cost = format!("{:.0} scrap", spec.scrap);
            let ink = if enough { FADED } else { BAD };
            self.text(&cost, middle + Vec2::Y * 17.0 * s, 12.0, ink, Side::Middle);
            let stands = shown.world.buildings_of(shown.base);
            let stands = stands.filter(|b| b.kind == kind).count();
            let stands = format!("You have {stands} here.");
            let only = owner.map(|clan| {
                let name = clan.name();
                if clan == shown.world.clan(shown.us) {
                    format!("Only the {name} build this.")
                } else {
                    format!("The {name} among us know how, as long as one of them is left.")
                }
            });
            let mut lines = vec![spec.purpose, &stands];
            if spec.places > 0 {
                lines.push(crate::words::HOLDS);
            }
            lines.extend(only.as_deref());
            self.hint(place, key, &lines);
        }
    }

    fn map(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        let side = (MAP * s).round();
        let at = size - Vec2::splat(side + EDGE * s);
        self.panel(at - Vec2::splat(4.0 * s), Vec2::splat(side + 8.0 * s));
        self.click(at, Vec2::splat(side), Button::Map(at, side));
        self.chart(shown, at, side, 48);
    }

    /// The land from above with everybody on it, `side` frame pixels wide and drawn in `cells` by
    /// `cells` patches.
    fn chart(&mut self, shown: &Shown, at: Vec2, side: f32, cells: u32) {
        let s = self.scale;
        let world = shown.world;
        let metres = world.land.size();
        let cell = side / cells as f32;
        let view = world.view(shown.us);
        for row in 0..cells {
            for column in 0..cells {
                let share = (Vec2::new(column as f32, row as f32) + 0.5) / cells as f32;
                let spot = (share - 0.5) * metres;
                let steep = world.land.slope(spot, 5.0).min(1.0);
                let lit = (0.8 + world.land.gradient(spot, 6.0).x * 0.7).clamp(0.45, 1.3);
                let tone =
                    Vec3::new(0.23, 0.145, 0.075).lerp(Vec3::new(0.10, 0.06, 0.04), steep * 0.6);
                let from = (at + Vec2::new(column as f32, row as f32) * cell).floor();
                let to = (at + Vec2::new(column as f32 + 1.0, row as f32 + 1.0) * cell).floor();
                let light = match world.known(shown.us, spot) {
                    Known::Now => 1.0,
                    Known::Before => 0.45,
                    Known::No => 0.0,
                };
                let color = Vec3::splat(0.012).lerp(tone * lit, light);
                self.rect(from, to - from, 0.0, color.extend(1.0));
            }
        }
        let place = |spot: Vec2| at + (spot / metres + 0.5) * side;
        // A frame in the colour of whoever holds the site.
        for (i, site) in world.sites.iter().enumerate() {
            if site.is_contested() {
                if !view.has_found(i as u32) {
                    continue;
                }
                let holder = world.holder(shown.us, i as u32);
                let color = holder.map_or(FADED, |tribe| banner(world.clan(tribe)));
                let wide = Vec2::splat(18.0 * s);
                self.outline((place(site.at) - wide / 2.0).round(), wide, color);
            }
        }
        for deposit in world.deposits.iter().filter(|d| view.left_of(d.id) > 0.0) {
            let color = (good_color(deposit.good) * 1.2).min(Vec3::ONE).extend(1.0);
            self.dot(place(deposit.at), 4.0, color);
        }
        let known = world.knowledge(shown.us);
        for building in &world.buildings {
            let seen = world.sees(shown.us, Target::Building(building.id));
            if seen && building.gone || !seen && !known.remembers(building.id) {
                continue;
            }
            let shade = if seen { 0.8 } else { 0.4 };
            let big = if building.kind == BuildingKind::Camp {
                8.0
            } else {
                5.0
            };
            self.dot(place(building.at), big + 1.5, Vec4::new(0.0, 0.0, 0.0, 0.8));
            self.dot(
                place(building.at),
                big,
                banner(world.clan(building.tribe)) * Vec3::splat(shade).extend(1.0),
            );
        }
        // Where somebody was seen a short while ago.
        for sighting in &known.units {
            let color = banner(world.clan(sighting.tribe)) * Vec3::splat(0.35).extend(1.0);
            self.dot(place(sighting.at), 3.0, color);
        }
        for person in world.people.iter().filter(|p| p.is_here()) {
            let seen = world.sees(shown.us, Target::Person(person.id));
            if seen && matches!(person.place, Place::Outside) {
                let big = if person.is_soldier() { 3.4 } else { 2.0 };
                self.dot(place(person.spot()), big, banner(world.clan(person.tribe)));
            }
        }
        for vehicle in world.vehicles.iter().filter(|v| !v.gone) {
            if !world.sees(shown.us, Target::Vehicle(vehicle.id)) {
                continue;
            }
            self.dot(place(vehicle.spot()), 4.4, INK);
            self.dot(
                place(vehicle.spot()),
                3.2,
                banner(world.clan(vehicle.tribe)),
            );
        }
        // The frame's corners, joined by dots.
        for i in 0..4 {
            if let (Some(a), Some(b)) = (shown.sight[i], shown.sight[(i + 1) % 4]) {
                for step in 0..14 {
                    let spot = a.lerp(b, step as f32 / 14.0);
                    if spot.abs().max_element() < metres / 2.0 {
                        self.dot(place(spot), 1.6, INK);
                    }
                }
            }
        }
        for news in shown.news.iter().filter(|n| n.bad && n.age < 6.0) {
            if let Some(spot) = news.at {
                let big = 6.0 + 10.0 * (news.age * 1.5).fract();
                self.dot(place(spot), big, BAD * Vec4::new(1.0, 1.0, 1.0, 0.45));
            }
        }
    }

    fn news(&mut self, shown: &Shown, size: Vec2, below: f32) {
        let s = self.scale;
        let mut y = below;
        for news in shown.news.iter().rev().take(7) {
            let shine = (1.0 - (news.age - 14.0) / 4.0).clamp(0.0, 1.0);
            if shine <= 0.0 {
                continue;
            }
            let wide = advance(&news.text, (14.0 * s).round()) + 18.0 * s;
            let line = Vec2::new(wide, 23.0 * s);
            let at = Vec2::new(size.x - wide - EDGE * s, y);
            self.rect(at, line, 4.0, PANEL * Vec4::new(1.0, 1.0, 1.0, shine));
            let color = if news.bad {
                Vec4::new(1.0, 0.32, 0.18, 1.0)
            } else {
                INK
            };
            let place = Vec2::new(at.x + 9.0 * s, at.y + line.y / 2.0);
            let color = color * Vec4::new(1.0, 1.0, 1.0, shine);
            self.text(&news.text, place, 14.0, color, Side::Left);
            if let Some(spot) = news.at {
                self.click(at, line, Button::Visit(spot));
            }
            y += line.y + 4.0 * s;
        }
    }

    /// One line on what the tribe needs next, or what the next click does.
    fn advice(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        let (text, color) = match (shown.refusal, shown.mode) {
            (Some(refusal), _) => (refusal.to_string(), Vec4::new(1.0, 0.32, 0.18, 1.0)),
            (None, Some(mode)) => (mode.to_owned(), Vec4::new(0.45, 0.95, 1.0, 1.0)),
            (None, None) => {
                let advice = || tables::advice(shown.world, shown.us, shown.base);
                match tables::held(shown.world, shown.us) {
                    Some((text, true)) => (text, GOOD),
                    Some((text, false)) => (text, BAD),
                    None => match advice() {
                        Some(text) => (text.to_owned(), GOLD),
                        None => return,
                    },
                }
            }
        };
        let wide = advance(&text, (15.0 * s).round()) + 26.0 * s;
        let bases = shown.world.bases_of(shown.us).count();
        let y = if bases > 1 { 96.0 } else { 66.0 };
        let at = Vec2::new(((size.x - wide) / 2.0).round(), y * s);
        let line = Vec2::new(wide, 26.0 * s);
        self.rect(at, line, 5.0, PANEL);
        self.text(&text, at + line / 2.0, 15.0, color, Side::Middle);
    }

    fn ending(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        let world = shown.world;
        let won = world.winner == Some(shown.us);
        let us = &world.tribes[shown.us.index()];
        let minutes = (world.seconds() / 60.0).round();
        let (title, line, color) = if won {
            let beaten: Vec<&str> = world
                .tribes
                .iter()
                .filter(|t| t.id != shown.us)
                .map(|t| t.clan.name())
                .collect();
            let (are, names) = match beaten.as_slice() {
                [one] => ("are", format!("The {one}")),
                [first @ .., last] => ("are", format!("The {} and {last}", first.join(", "))),
                [] => ("is", "Nobody".to_owned()),
            };
            let line = format!("{names} {are} beaten after {minutes:.0} minutes.");
            ("THE WASTELAND IS YOURS", line, GOLD)
        } else {
            let how = match us.defeat {
                Some(dustline_sim::world::Defeat::Deserted) => "Nobody of your tribe is left.",
                Some(dustline_sim::world::Defeat::Childless) => {
                    "No other generation could follow, and the last of you gave up."
                }
                Some(dustline_sim::world::Defeat::Conquered) => {
                    "Your last camp is another's now, and your people live on among them."
                }
                _ => "Your camp has fallen and nobody is left to fight for it.",
            };
            ("YOUR TRIBE IS NO MORE", how.to_owned(), BAD)
        };
        let panel = Vec2::new(500.0, 196.0) * s;
        let at = ((size - panel) / 2.0).round();
        self.panel(at, panel);
        let middle = at.x + panel.x / 2.0;
        self.text(
            title,
            Vec2::new(middle, at.y + 34.0 * s),
            28.0,
            color,
            Side::Middle,
        );
        self.text(
            &line,
            Vec2::new(middle, at.y + 68.0 * s),
            16.0,
            INK,
            Side::Middle,
        );
        let line = format!(
            "{} were born to you, {} came from the beaten. {} died, {} left. {} enemies fell.",
            us.born, us.taken_in, us.dead, us.left, us.kills
        );
        self.text(
            &line,
            Vec2::new(middle, at.y + 94.0 * s),
            14.0,
            FADED,
            Side::Middle,
        );
        let key = Vec2::new(190.0, 40.0) * s;
        let left = Vec2::new(middle - key.x - 8.0 * s, at.y + 132.0 * s);
        self.push("Another skirmish", left, key, true, true, Button::ToMenu);
        let right = Vec2::new(middle + 8.0 * s, left.y);
        if world.is_over() {
            self.push("This land again", right, key, false, true, Button::Restart);
        } else {
            self.push("Watch the others", right, key, false, true, Button::Watch);
        }
    }
}

/// Whether somebody does not do what they are there for.
pub fn is_idle(person: &Person) -> bool {
    person.is_up() && person.order.is_none() && person.training.is_none() && person.lack.is_some()
}

/// Whoever has the worst troubles first.
pub fn worst(world: &World, person: &Person) -> f32 {
    let grief = world.tribes[person.tribe.index()].grief;
    let troubles: f32 = person
        .grievances(grief)
        .iter()
        .map(|(_, weight)| weight)
        .sum();
    let hurt = if person.down.is_some() { 3.0 } else { 0.0 };
    let idle = if is_idle(person) { 0.05 } else { 0.0 };
    hurt + troubles + (1.0 - person.morale) * 0.5 + idle
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Left;
    use dustline_sim::Setup;

    fn shown<'a>(world: &'a World, selection: &'a Selection, settings: &'a Settings) -> Shown<'a> {
        Shown {
            world,
            us: TribeId(0),
            base: BaseId(0),
            selection,
            pointer: Vec2::ZERO,
            paused: false,
            speed: 1,
            trend: [0.0, -12.0, 3.0, 0.0],
            news: &[],
            people_open: false,
            choosing: None,
            help_open: false,
            sort: Sort::Trouble,
            scroll: 0,
            mode: None,
            settings,
            bars: &[],
            sight: [None; 4],
            frame: None,
            refusal: None,
            menu: None,
            watching: false,
        }
    }

    #[test]
    fn what_the_player_needs_is_on_the_screen_at_every_size() {
        let setup = Setup::against(1, LandSize::Large, 4, Difficulty::Easy);
        let world = World::new(&setup.under(FogOfWar::Mapped));
        let settings = Settings::open(false);
        let selection = Selection {
            units: vec![Unit::Vehicle(VehicleId(0))],
            thing: None,
        };
        for (size, density) in [
            (Vec2::new(1280.0, 720.0), 1.0),
            (Vec2::new(3840.0, 2160.0), 2.0),
            (Vec2::new(1024.0, 768.0), 1.0),
            (Vec2::new(844.0 * 3.0, 390.0 * 3.0), 3.0),
        ] {
            let mut hud = Hud::default();
            hud.lay_out(&shown(&world, &selection, &settings), size, density);
            let haul = tables::nearest_site(&world, TribeId(0), world.bases[0].at).unwrap();
            let trades = Profession::TRADES.map(|trade| Button::Choose(Choice::Trade(trade)));
            let buildings = world.buildings_for(TribeId(0));
            let buildings: Vec<Button> = buildings.map(Button::Build).collect();
            assert_eq!(buildings.len(), 11);
            let orders = [
                Button::Haul(haul),
                Button::Found,
                Button::Hold,
                Button::Quarter(false),
                Button::Pause,
            ];
            for button in trades.into_iter().chain(buildings).chain(orders) {
                let region = hud
                    .regions
                    .iter()
                    .find(|r| r.button == button)
                    .unwrap_or_else(|| panic!("{button:?} is missing at {size}"));
                assert!(region.from.cmpge(Vec2::ZERO).all() && region.to.cmple(size).all());
                // Nothing lies over it.
                let middle = (region.from + region.to) / 2.0;
                assert_eq!(hud.button(middle), Some(button), "{size}");
            }
        }
    }

    /// Every button of the screen before a match can be reached, whatever the window's shape.
    #[test]
    fn a_skirmish_can_be_set_up_at_every_size() {
        let setup = Setup::against(1, LandSize::Large, 4, Difficulty::Hard);
        let world = World::new(&setup);
        let settings = Settings::open(false);
        let selection = Selection::default();
        let mut menu = Menu::new(setup, Left::Refused("the match is too old".into()));
        for size in [
            Vec2::new(1280.0, 720.0),
            Vec2::new(1920.0, 1080.0),
            Vec2::new(844.0, 390.0),
            Vec2::new(800.0, 1100.0),
        ] {
            let mut hud = Hud::default();
            let mut look = |menu: &Menu| {
                let shown = Shown {
                    menu: Some(menu),
                    ..shown(&world, &selection, &settings)
                };
                hud.lay_out(&shown, size, 1.0);
                for region in hud.regions.iter().filter(|r| r.button != Button::Panel) {
                    assert!(region.from.cmpge(Vec2::ZERO).all() && region.to.cmple(size).all());
                    let middle = (region.from + region.to) / 2.0;
                    assert_eq!(hud.button(middle), Some(region.button), "{size}");
                }
                hud.regions.iter().map(|r| r.button).collect::<Vec<_>>()
            };
            let full = look(&menu);
            assert!(full.contains(&Button::Begin) && full.contains(&Button::NewSeed));
            assert!(full.contains(&Button::Skill(3, Difficulty::Easy)));
            assert!(full.contains(&Button::Against(3)));
            for clan in Clan::ALL {
                assert!(full.contains(&Button::Lead(clan)));
            }
            assert!(full.contains(&Button::Fog(FogOfWar::Off)));
            assert!(!full.contains(&Button::Continue) && !full.contains(&Button::MoreRivals));
            menu.drop_rival();
            assert!(look(&menu).contains(&Button::MoreRivals));
            menu.add_rival();
        }
    }

    #[test]
    fn everybody_is_listed_with_their_name() {
        let world = World::new(&Setup::duel(2));
        let settings = Settings::open(false);
        let selection = Selection::default();
        let mut hud = Hud::default();
        let list = Shown {
            people_open: true,
            ..shown(&world, &selection, &settings)
        };
        hud.lay_out(&list, Vec2::new(1280.0, 720.0), 1.0);
        let rows = hud
            .regions
            .iter()
            .filter(|r| matches!(r.button, Button::Pick(_)));
        assert!(rows.count() >= 15);
    }

    /// Whoever is made for a profession and has none comes first, and nobody is kept from it.
    #[test]
    fn the_most_suited_are_offered_first() {
        let world = World::new(&Setup::duel(2));
        let settings = Settings::open(false);
        let selection = Selection::default();
        for trade in Profession::TRADES {
            let list = Shown {
                choosing: Some(Choice::Trade(trade)),
                ..shown(&world, &selection, &settings)
            };
            let all = choosing::candidates(&list, trade);
            // Whoever has a trade already comes after those who have none.
            let hands = all.iter().filter(|p| p.profession == Profession::Hand);
            let suits: Vec<f32> = hands.map(|p| p.attributes.suit(trade)).collect();
            assert!(suits.is_sorted_by(|a, b| a >= b), "{trade:?}: {suits:?}");
            for sex in Sex::ALL {
                assert!(all.iter().any(|p| p.sex == sex));
            }
            let mut hud = Hud::default();
            hud.lay_out(&list, Vec2::new(1280.0, 720.0), 1.0);
            let first = Button::Teach(all[0].id, trade);
            assert!(hud.regions.iter().any(|r| r.button == first));
        }
    }

    #[test]
    fn the_font_has_every_character_the_panels_use() {
        for character in "−+·×–/%?".chars() {
            assert!(
                crate::ui::FONT.lookup_glyph_index(character) != 0,
                "{character}"
            );
        }
    }
}
