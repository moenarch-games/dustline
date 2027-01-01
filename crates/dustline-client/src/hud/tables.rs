//! The larger panels: what is selected, everybody in a list, and the help.

use super::choosing::figure;
use super::{
    BAD, Button, Choice, EDGE, FADED, GOLD, Hud, INK, LIT, MAP, Selection, Setting, Shown, Side,
    Sort, Thing, is_idle, mood, needs, sex_mark, worst,
};
use crate::stage::banner;
use crate::words;
use dustline_sim::body::{Attribute, counts_for};
use dustline_sim::combat::PLATES;
use dustline_sim::family;
use dustline_sim::people::RETRAINING;
use dustline_sim::vehicle::TANK;
use dustline_sim::{
    BaseId, Building, BuildingId, BuildingKind, Known, Order, Person, PersonId, Profession,
    Refusal, Resource, Source, TribeId, Unit, VehicleId, VehicleKind, World,
};
use render_engine::glam::{Vec2, Vec4};

/// The site worth hauling from: the nearest to `home` that nobody's camp stands at.
pub fn nearest_site(world: &World, us: TribeId, home: Vec2) -> Option<u32> {
    let view = world.view(us);
    let sites = (0..world.sites.len() as u32).filter(|i| {
        world.sites[*i as usize].is_contested()
            && view.has_found(*i)
            && view.left_at(*i).total() > 20.0
    });
    let far = |i: &u32| world.sites[*i as usize].at.distance(home);
    sites.min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// What the tribe should do next, while something obvious is missing.
pub fn advice(world: &World, us: TribeId, base: BaseId) -> Option<&'static str> {
    if world.is_over() {
        return None;
    }
    let census = world.census(us);
    if !census.has_future() {
        return Some(if census.women + census.girls == 0 {
            "No woman is left: without one the tribe ends soon"
        } else {
            "No man is left: without one the tribe ends soon"
        });
    }
    if census.women < 4 || census.men < 4 {
        return Some(if census.women < census.men {
            "Few women are left: keep them safe, or no children follow"
        } else {
            "Few men are left: keep them safe, or no children follow"
        });
    }
    let count = |trade: Profession| {
        world
            .folk(us)
            .filter(|p| p.training.map_or(p.profession, |t| t.to) == trade)
            .count()
    };
    let armed: usize = Profession::TRADES
        .into_iter()
        .filter(|trade| trade.is_armed())
        .map(count)
        .sum();
    let stands = |kind| world.buildings_of(base).any(|b| b.kind == kind);
    let people = world.residents(base).count();
    let stock = world.bases.get(base.index())?.stock;
    let near = world.sites.iter().enumerate().find(|(_, site)| {
        !site.is_contested()
            && site.at.distance(world.bases[base.index()].at) < dustline_sim::world::CARRY_REACH
    });
    let left: f32 = near.map_or(1.0, |(i, _)| {
        let there = world.deposits.iter().filter(|d| d.site == Some(i as u32));
        there
            .filter(|d| d.good == Resource::Scrap)
            .map(|d| d.amount)
            .sum()
    });
    let trucks = world.vehicles_of(us).any(|v| v.kind.hauls());
    let hauls = world.vehicles_of(us).any(|v| v.route.is_some());
    let clan = world.clan(us);
    let own = clan.own_building().filter(|kind| {
        let built = world
            .buildings
            .iter()
            .any(|b| b.tribe == us && b.kind == *kind && !b.gone);
        !built && stock[Resource::Scrap] >= kind.spec().scrap
    });
    Some(
        if world.folk(us).any(|p| p.down.is_some()) && count(Profession::Medic) == 0 {
            "People are bleeding: teach somebody to be a medic"
        } else if count(Profession::Farmer) < 3 {
            "Teach farmers: one feeds about six people"
        } else if !stands(BuildingKind::Greenhouse) {
            "Farmers need a greenhouse: build one"
        } else if count(Profession::Mechanic) == 0 {
            "A mechanic builds three times as fast: teach one"
        } else if stock[Resource::Water] < 25.0 && !stands(BuildingKind::Condenser) {
            "Water runs low: build a condenser"
        } else if world.beds(base) < world.sleepers(base)
            && !unbuilt(world, base, BuildingKind::Shelter)
        {
            "Not everybody has a bed: build a shelter"
        } else if let (Some(kind), true) = (own, count(Profession::Farmer) >= 3) {
            match kind {
                BuildingKind::LanternHouse => {
                    "Build a lantern house: only the Lanternfolk teach their children a trade"
                }
                BuildingKind::DeepWell => "Dig the deep well: only the Thornwell have one",
                _ => "Build an eyrie: only the Kestrels see and shoot that far",
            }
        } else if count(Profession::Scout) == 0
            && !world.sees_all(us)
            && world.view(us).camps().next().is_none()
        {
            "Nobody knows who else lives here, or where the sites are: teach a scout"
        } else if armed < 4 {
            "Teach soldiers before the first raid, in about five minutes"
        } else if count(Profession::Driver) == 0 {
            "Teach a driver: the truck can haul from the sites farther away"
        } else if left < 60.0 && !hauls && !trucks {
            "The near site runs dry and there is no truck: make one in a workshop"
        } else if left < 60.0 && !hauls && world.bases_of(us).count() < 2 {
            "The near site runs dry: let the truck haul from another, or found a base there"
        } else if armed >= 4 && hauls && !is_escorted(world, us) {
            "Nobody is with the truck: two raiders would take it and its load. Send an escort (T)"
        } else if people / 6 > count(Profession::Farmer) {
            "More mouths than farmers: teach another"
        } else {
            return None;
        },
    )
}

/// Whether somebody with a weapon goes with a truck that hauls, or guards where it loads.
fn is_escorted(world: &World, us: TribeId) -> bool {
    let guards = |order: Option<Order>| match order {
        Some(Order::Escort {
            unit: Unit::Vehicle(id),
        }) => world.vehicles[id.index()].route.is_some(),
        Some(Order::Guard { at }) => world.vehicles_of(us).any(|v| match v.route {
            Some((route, _)) => match route.from {
                Source::Site(site) => world.sites[site as usize].at.distance(at) < 60.0,
                Source::Base(_) => false,
            },
            None => false,
        }),
        _ => false,
    };
    world.folk(us).any(|p| p.is_soldier() && guards(p.order))
        || world
            .vehicles_of(us)
            .any(|v| v.is_manned() && guards(v.order))
}

/// Which camp is held just now, and whether that is good: ours by them, or one of theirs by us.
pub fn held(world: &World, us: TribeId) -> Option<(String, bool)> {
    let held = |base: &dustline_sim::Base| {
        let (by, seconds) = base.held.filter(|_| !base.lost)?;
        let left = (dustline_sim::conquest::YIELDING - seconds).max(0.0);
        if base.tribe == us {
            let name = words::people(world, us, by);
            let text = format!("The {name} hold our camp: it is theirs in {left:.0} s");
            Some((text, false))
        } else {
            let name = words::people(world, us, base.tribe);
            let text = format!("We hold a camp of the {name}: it is ours in {left:.0} s");
            (by == us).then_some((text, true))
        }
    };
    let mut all: Vec<_> = world.bases.iter().filter_map(held).collect();
    all.sort_by_key(|(_, good)| *good);
    all.into_iter().next()
}

fn unbuilt(world: &World, base: BaseId, kind: BuildingKind) -> bool {
    let mut stands = world.buildings_of(base);
    stands.any(|b| b.kind == kind && b.built < 1.0)
}

impl Hud {
    /// What is selected, and the keys for it.
    pub(super) fn selected(&mut self, shown: &Shown, size: Vec2) {
        let Selection { units, thing } = shown.selection;
        if units.is_empty() && thing.is_none() {
            return;
        }
        let s = self.scale;
        // Between the building panel and the map.
        let left = (EDGE + 417.0 + EDGE) * s;
        let right = size.x - (EDGE + MAP + 4.0 + EDGE) * s;
        let wide = (right - left).min(620.0 * s);
        let high = 190.0 * s;
        let at = Vec2::new(
            ((left + right - wide) / 2.0).round(),
            size.y - high - EDGE * s,
        );
        self.panel(at, Vec2::new(wide, high));
        let world = shown.world;
        match (units.as_slice(), thing) {
            ([Unit::Person(id)], _) => {
                let person = &world.people[id.index()];
                self.one_person(shown, person, at, wide);
                let taught = Profession::TRADES
                    .into_iter()
                    .any(|trade| world.may_learn(person, trade).is_ok());
                if person.is_grown() || taught || person.training.is_some() {
                    self.people_keys(shown, at, wide);
                } else {
                    let left = (family::GROWN - person.years)
                        * family::YEAR
                        * world.ways(shown.us).childhood;
                    let helps = if person.is_helping() {
                        "Lends a hand with small loads."
                    } else {
                        "Too young to work."
                    };
                    let text = format!("{helps} Grown up in {left:.0} s, if fed.");
                    let place = at + Vec2::new(14.0, 112.0) * s;
                    self.text(&text, place, 14.0, INK, Side::Left);
                }
            }
            ([Unit::Vehicle(id)], _) => self.one_vehicle(shown, *id, at, wide),
            ([], Some(Thing::Building(id))) => self.one_building(shown, *id, at, wide),
            ([], Some(Thing::Deposit(id))) => {
                let deposit = &world.deposits[id.index()];
                let what = if deposit.is_wreck() {
                    "A dead machine: only scavengers can take it apart"
                } else {
                    "A deposit"
                };
                self.heading(at, deposit.good.name(), what, INK);
                let amount = world.view(shown.us).left_of(*id);
                let stake = world.knowledge(shown.us).stake(*id);
                let seen = world.known(shown.us, deposit.at) == Known::Now;
                let exact = world.sees_all(shown.us) || stake.is_some_and(|s| s.exact);
                let ago = stake.map_or(0.0, |s| world.seconds() - s.when);
                let when = match (seen, exact) {
                    (true, true) => String::new(),
                    (true, false) => ", by the look of it: a scout measures it".to_owned(),
                    (false, _) => format!(", seen {} ago", words::while_ago(ago)),
                };
                let about = if exact { "" } else { "about " };
                let text = format!("{about}{amount:.0} of {:.0} left{when}", deposit.full);
                self.text(&text, at + Vec2::new(14.0, 48.0) * s, 15.0, INK, Side::Left);
                let bar = Vec2::new(220.0, 9.0) * s;
                let share = amount / deposit.full;
                self.bar(at + Vec2::new(14.0, 64.0) * s, bar, share, mood(share));
                let text = "People gather what is near their camp by themselves. It is open work.";
                self.text(
                    text,
                    at + Vec2::new(14.0, 96.0) * s,
                    13.0,
                    FADED,
                    Side::Left,
                );
                let text = "A truck brings what is farther: select it and right-click here.";
                self.text(
                    text,
                    at + Vec2::new(14.0, 114.0) * s,
                    13.0,
                    FADED,
                    Side::Left,
                );
            }
            ([], Some(Thing::Enemy(unit))) => {
                let (title, health) = match unit {
                    Unit::Person(id) => {
                        let person = &world.people[id.index()];
                        (person.profession.name(), person.health / 100.0)
                    }
                    Unit::Vehicle(id) => {
                        let vehicle = &world.vehicles[id.index()];
                        let build = vehicle.kind.build();
                        (build.name, vehicle.health / build.toughness)
                    }
                };
                let tribe = world.unit_tribe(*unit).unwrap_or(TribeId(1));
                let clan = world.clan(tribe);
                self.heading(at, title, clan.name(), banner(clan));
                let bar = Vec2::new(220.0, 9.0) * s;
                self.bar(at + Vec2::new(14.0, 40.0) * s, bar, health, mood(health));
                self.known(clan, at + Vec2::Y * 54.0 * s, wide);
            }
            _ => {
                self.many(shown, at, wide);
                self.people_keys(shown, at, wide);
            }
        }
    }

    /// What is known of a people somebody has seen: strong in, lacks, how it fights.
    fn known(&mut self, clan: dustline_sim::Clan, at: Vec2, wide: f32) {
        let s = self.scale;
        let lore = clan.lore();
        let lines = [
            ("Strong", lore.strength[0], INK),
            ("", lore.strength[1], INK),
            ("Lacks", lore.price[0], INK),
            ("", lore.price[1], INK),
            ("Fight", lore.fights, GOLD),
        ];
        for (i, (what, line, ink)) in lines.into_iter().enumerate() {
            let place = at + Vec2::new(14.0, 8.0 + 19.0 * i as f32) * s;
            self.text(what, place, 12.0, FADED, Side::Left);
            let line = self.fitted(line, 13.0, wide - 74.0 * s);
            self.text(&line, place + Vec2::X * 46.0 * s, 13.0, ink, Side::Left);
        }
    }

    fn heading(&mut self, at: Vec2, title: &str, beside: &str, color: Vec4) {
        let s = self.scale;
        let place = at + Vec2::new(14.0, 19.0) * s;
        self.text(title, place, 18.0, color, Side::Left);
        let after = crate::ui::advance(title, (18.0 * s).round()) + 14.0 * s;
        self.text(beside, place + Vec2::X * after, 14.0, FADED, Side::Left);
    }

    fn one_person(&mut self, shown: &Shown, person: &Person, at: Vec2, wide: f32) {
        let s = self.scale;
        let trade = match person.profession {
            Profession::Hand => "no profession".to_owned(),
            trade => {
                let plates = if person.plated { ", in plates" } else { "" };
                format!(
                    "{}{plates}, skill {:.0}%",
                    trade.name(),
                    person.skill * 100.0
                )
            }
        };
        let trade = if person.is_grown() {
            format!("{}, {trade}", words::who(person))
        } else {
            words::who(person)
        };
        let trade = if person.origin == person.tribe {
            trade
        } else {
            let own = shown.world.clan(person.origin).name();
            format!("{trade}, of the {own}")
        };
        self.heading(at, &person.name, &trade, INK);
        let text = words::doing(shown.world, person);
        let room = wide - 290.0 * s;
        let text = self.fitted(&text, 15.0, room);
        self.text(&text, at + Vec2::new(14.0, 43.0) * s, 15.0, INK, Side::Left);
        let troubles = words::troubles(shown.world, person);
        let (text, color) = if troubles.is_empty() {
            ("Nothing to complain about".to_owned(), FADED)
        } else {
            (troubles.join(", "), GOLD)
        };
        let text = self.fitted(&text, 14.0, room);
        self.text(
            &text,
            at + Vec2::new(14.0, 63.0) * s,
            14.0,
            color,
            Side::Left,
        );
        if let Some(text) = words::family(shown.world, person) {
            let text = self.fitted(&text, 13.0, room);
            let place = at + Vec2::new(14.0, 79.0) * s;
            self.text(&text, place, 13.0, FADED, Side::Left);
        }
        for (i, (name, share)) in needs(person).into_iter().enumerate() {
            let y = at.y + (14.0 + 15.0 * i as f32) * s;
            let x = at.x + wide - 132.0 * s;
            self.text(name, Vec2::new(x, y), 12.0, FADED, Side::Left);
            let bar = Vec2::new(x + 46.0 * s, y - 3.5 * s);
            self.bar(bar, Vec2::new(72.0, 7.0) * s, share, mood(share));
        }
        // What they are born with; what counts in their profession stands out.
        let counts = counts_for(person.profession);
        for (i, attribute) in Attribute::ALL.into_iter().enumerate() {
            let place = at + Vec2::new(wide - 262.0 * s, (13.0 + 13.0 * i as f32) * s);
            let counted = counts.iter().any(|(a, _)| *a == attribute);
            let ink = if counted { GOLD } else { FADED };
            self.text(attribute.name(), place, 12.0, ink, Side::Left);
            let value = figure(person.attributes[attribute]);
            let beside = place + Vec2::X * 110.0 * s;
            self.text(&value, beside, 13.0, INK, Side::Right);
            let from = place - Vec2::Y * 7.0 * s;
            let usual = attribute.mean(person.sex);
            let usual = format!("{} is usual for a {}", figure(usual), person.sex.name());
            let size = Vec2::new(114.0, 13.0) * s;
            let heir = words::heir(shown.world, person, attribute);
            let mut lines = vec![attribute.purpose(), &usual];
            lines.extend(heir.as_deref());
            self.hint(from, size, &lines);
        }
    }

    fn many(&mut self, shown: &Shown, at: Vec2, _: f32) {
        let s = self.scale;
        let world = shown.world;
        let people: Vec<&Person> = shown
            .selection
            .people()
            .map(|id| &world.people[id.index()])
            .collect();
        let vehicles = shown.selection.vehicles().count();
        let title = format!("{} selected", people.len() + vehicles);
        let mut parts = Vec::new();
        for trade in Profession::ALL {
            let count = people.iter().filter(|p| p.profession == trade).count();
            if count > 0 {
                let name = if trade == Profession::Hand {
                    "without profession"
                } else {
                    trade.name()
                };
                parts.push(format!("{count} {name}"));
            }
        }
        for kind in VehicleKind::ALL {
            let count = shown
                .selection
                .vehicles()
                .filter(|id| world.vehicles[id.index()].kind == kind)
                .count();
            if count > 0 {
                parts.push(format!("{count} {}", kind.build().name));
            }
        }
        self.heading(at, &title, &parts.join(", "), INK);
        if people.is_empty() {
            return;
        }
        for (i, need) in [0, 1, 2, 3, 4].into_iter().enumerate() {
            let mean = people.iter().map(|p| needs(p)[need].1).sum::<f32>() / people.len() as f32;
            let place = at + Vec2::new(14.0 + 112.0 * i as f32, 44.0) * s;
            self.text(needs(people[0])[need].0, place, 12.0, FADED, Side::Left);
            let bar = place + Vec2::new(0.0, 9.0 * s);
            self.bar(bar, Vec2::new(98.0, 7.0) * s, mean, mood(mean));
        }
    }

    /// Orders and lessons for the people who are selected.
    fn people_keys(&mut self, shown: &Shown, at: Vec2, wide: f32) {
        let s = self.scale;
        let world = shown.world;
        let people: Vec<PersonId> = shown.selection.people().collect();
        let ordered = people
            .iter()
            .any(|id| world.people[id.index()].order.is_some())
            || shown
                .selection
                .vehicles()
                .any(|id| world.vehicles[id.index()].is_wanted());
        // Whether those who might run are kept in, if there are any.
        let mut unwilling = people
            .iter()
            .map(|id| &world.people[id.index()])
            .filter(|p| p.uprooted > 0.0 && p.is_grown())
            .map(|p| p.kept);
        let unwilling = unwilling
            .next()
            .map(|first| first || unwilling.any(|kept| kept));
        let gap = 5.0 * s;
        let y = at.y + 90.0 * s;
        let mut keys = vec![
            (
                "Guard here (G)",
                Button::Hold,
                true,
                "They keep this place, and by turns go home to eat, sleep and heal. Whoever is sent somewhere does so there.",
            ),
            match unwilling {
                None => (
                    "Escort (T)",
                    Button::Escort,
                    true,
                    "Then click whom to stay with.",
                ),
                Some(true) => (
                    "Let them out",
                    Button::Keep(false),
                    true,
                    "They work outside too, gather and drive. Out there they may run away.",
                ),
                Some(false) => (
                    "Keep them in",
                    Button::Keep(true),
                    true,
                    "They work in the camp and its buildings only. Nobody runs from there.",
                ),
            },
            (
                "Fall back (B)",
                Button::FallBack,
                true,
                "They run to the nearest camp of ours and stop for nobody.",
            ),
            (
                "Back to work (X)",
                Button::Release,
                ordered,
                "Ends their orders. Without orders soldiers guard the camp.",
            ),
        ];
        let bare = |id: &&PersonId| world.may_wear_plates(&world.people[id.index()]);
        let bare = people.iter().filter(bare).count();
        let price = world.plates_cost(shown.us).unwrap_or(PLATES);
        let plates = format!("Plates: {:.0} scrap", bare.max(1) as f32 * price);
        if people
            .iter()
            .any(|id| world.people[id.index()].is_soldier() && !world.people[id.index()].plated)
        {
            keys.push((
                &plates,
                Button::Plate,
                bare > 0,
                "A mechanic with a workshop makes them, a better one from less scrap. They stop much of a rifle shot; long rifles and guns on wheels go through.",
            ));
        }
        if unwilling.is_some() {
            keys.push((
                "Let them go",
                Button::LetGo,
                true,
                "Whoever was taken goes back to their own people, or away if those have no camp any more.",
            ));
        }
        if let [one] = people.as_slice()
            && world.people[one.index()].is_single()
        {
            keys.push((
                "Find a partner",
                Button::Choose(Choice::Partner(*one)),
                true,
                "Children take after their mother or father in each attribute. Left alone, singles find each other by chance.",
            ));
        }
        let count = keys.len() as f32;
        let key = Vec2::new((wide - 28.0 * s - (count - 1.0) * gap) / count, 25.0 * s);
        for (i, (label, button, able, tip)) in keys.into_iter().enumerate() {
            let place = Vec2::new(at.x + 14.0 * s + i as f32 * (key.x + gap), y);
            self.push(label, place, key, false, able, button);
            self.hint(place, key, &[tip]);
        }
        if people.is_empty() {
            return;
        }
        let y = y + key.y + 5.0 * s;
        let first = &world.people[people[0].index()];
        if let Some(training) = first.training
            && people.len() == 1
        {
            let share = 1.0 - training.left / training.seconds;
            let text = format!("Learning to be a {}", training.to.name().to_lowercase());
            self.text(
                &text,
                Vec2::new(at.x + 14.0 * s, y + 10.0 * s),
                14.0,
                GOLD,
                Side::Left,
            );
            let bar = Vec2::new(at.x + 220.0 * s, y + 6.0 * s);
            self.bar(bar, Vec2::new(wide - 236.0 * s, 9.0 * s), share, GOLD);
            return;
        }
        // Two rows of five.
        let count = Profession::TRADES.len().div_ceil(2);
        let across = wide - 28.0 * s - (count as f32 - 1.0) * gap;
        let key = Vec2::new(across / count as f32, 31.0 * s);
        for (i, trade) in Profession::TRADES.into_iter().enumerate() {
            let (column, line) = ((i % count) as f32, (i / count) as f32);
            let place = Vec2::new(
                at.x + 14.0 * s + column * (key.x + gap),
                y + line * (key.y + 3.0 * s),
            );
            let learners: Vec<_> = people
                .iter()
                .filter(|id| {
                    let person = &world.people[id.index()];
                    world.may_learn(person, trade).is_ok()
                })
                .map(|id| world.terms(*id, trade))
                .collect();
            let able = !learners.is_empty();
            let scrap: f32 = learners.iter().map(|t| t.scrap).sum();
            let longest = learners.iter().map(|t| t.seconds).fold(0.0, f32::max);
            let lost = learners.iter().map(|t| t.lost_skill).fold(0.0, f32::max);
            self.push("", place, key, false, able, Button::Train(trade));
            let middle = place + Vec2::new(key.x / 2.0, 10.0 * s);
            let ink = if able { INK } else { FADED };
            self.text(trade.name(), middle, 13.0, ink, Side::Middle);
            if !able {
                let refused = |id: &PersonId| {
                    let person = &world.people[id.index()];
                    world.may_learn(person, trade) == Err(Refusal::Untrusted)
                };
                if people.iter().any(refused) {
                    self.hint(place, key, &[&Refusal::Untrusted.to_string()]);
                }
                continue;
            }
            let again = scrap > 0.0;
            let cost = if again {
                format!("{longest:.0} s, {scrap:.0} scrap")
            } else {
                format!("{longest:.0} s")
            };
            let ink = if again { BAD } else { FADED };
            self.text(&cost, middle + Vec2::Y * 13.0 * s, 11.0, ink, Side::Middle);
            if again {
                let price = format!(
                    "A change of profession: {RETRAINING:.0} times as long, {scrap:.0} scrap,"
                );
                let loss = format!(
                    "all skill is lost ({:.0}%) and morale suffers.",
                    lost * 100.0
                );
                self.hint(place, key, &[trade.purpose(), &price, &loss]);
            } else {
                let own = words::lesson(world.clan(shown.us), trade);
                let first = own.unwrap_or("A first profession is quick to learn.");
                self.hint(place, key, &[trade.purpose(), first]);
            }
        }
    }

    fn one_vehicle(&mut self, shown: &Shown, id: VehicleId, at: Vec2, wide: f32) {
        let s = self.scale;
        let world = shown.world;
        let vehicle = &world.vehicles[id.index()];
        let build = vehicle.kind.build();
        let doing = words::driving(world, vehicle);
        self.heading(at, build.name, &doing, INK);
        let driver = vehicle.driver.map_or("nobody".to_owned(), |id| {
            world.people[id.index()].name.clone()
        });
        let riders = words::names(world, vehicle.riders.iter().copied());
        let text = format!("Driver: {driver}.  Aboard: {riders}");
        let text = self.fitted(&text, 14.0, wide - 220.0 * s);
        self.text(&text, at + Vec2::new(14.0, 43.0) * s, 14.0, INK, Side::Left);
        let load = words::goods(|good| vehicle.cargo[good]);
        let text = format!("Carries {load}.  Hauled {:.0} in all", vehicle.delivered);
        let text = self.fitted(&text, 14.0, wide - 220.0 * s);
        self.text(
            &text,
            at + Vec2::new(14.0, 63.0) * s,
            14.0,
            FADED,
            Side::Left,
        );
        let bars = [
            ("Hull", vehicle.health / build.toughness),
            ("Fuel", vehicle.fuel / TANK),
            ("Load", vehicle.cargo.total() / build.cargo),
        ];
        for (i, (name, share)) in bars.into_iter().enumerate() {
            let y = at.y + (16.0 + 18.0 * i as f32) * s;
            let x = at.x + wide - 190.0 * s;
            self.text(name, Vec2::new(x, y), 12.0, FADED, Side::Left);
            let bar = Vec2::new(x + 52.0 * s, y - 3.5 * s);
            let color = if name == "Load" { GOLD } else { mood(share) };
            self.bar(bar, Vec2::new(124.0, 7.0) * s, share, color);
        }
        let truck = vehicle.kind.hauls();
        let price = world.ways(shown.us).founding.map(|(needs, _)| {
            format!(
                "Then click where. It loads {} at the camp",
                words::goods(|good| needs[good])
            )
        });
        let mut keys = vec![(
            "Guard here (G)",
            Button::Hold,
            true,
            ["It keeps this place, and drives home to refuel.", ""],
        )];
        let home = world.bases[shown.base.index()].at;
        let site = nearest_site(world, shown.us, home);
        let from = site.map_or("No site is known".to_owned(), |site| {
            let name = words::site(world, site);
            format!("Haul: {}", name.trim_start_matches("the "))
        });
        if truck {
            keys.push((
                &from,
                Button::Haul(site.unwrap_or(0)),
                vehicle.route.is_none() && site.is_some(),
                [
                    "It fetches what the base is shortest of, again and again. Right-click any other",
                    "site to haul from there. Raiders wait for haulers: send an escort.",
                ],
            ));
            keys.push((
                "Found a base",
                Button::Found,
                vehicle.founding.is_none() && price.is_some(),
                [
                    price
                        .as_deref()
                        .unwrap_or("Our people never leave their well for another camp."),
                    "It sets a new camp up there. Then send people to live there.",
                ],
            ));
        }
        keys.push((
            "Escort (T)",
            Button::Escort,
            true,
            if vehicle.kind.hauls() {
                [
                    "Then click whom it stays with.",
                    "With people it takes food and water along, and they live on that far from home.",
                ]
            } else {
                ["Then click whom it stays with.", ""]
            },
        ));
        let aboard = !vehicle.riders.is_empty();
        keys.push((
            "All out",
            Button::Unload(id),
            aboard,
            ["Everybody but the driver gets out.", ""],
        ));
        keys.push((
            "End orders (X)",
            Button::Release,
            vehicle.is_wanted(),
            ["It parks and waits. B brings it home.", ""],
        ));
        let gap = 5.0 * s;
        let key = Vec2::new((wide - 28.0 * s - 2.0 * gap) / 3.0, 28.0 * s);
        for (i, (label, button, able, tip)) in keys.into_iter().enumerate() {
            let place = at
                + Vec2::new(
                    14.0 * s + (i % 3) as f32 * (key.x + gap),
                    84.0 * s + (i / 3) as f32 * (key.y + gap),
                );
            let label = self.fitted(label, 14.0, key.x - 8.0 * s);
            self.push(&label, place, key, false, able, button);
            let lines = if tip[1].is_empty() {
                &tip[..1]
            } else {
                &tip[..]
            };
            self.hint(place, key, lines);
        }
        if build.gun.is_some() && !aboard {
            let text = "Its gun needs a gunner: select a soldier and right-click it.";
            let place = at + Vec2::new(14.0, 152.0) * s;
            self.text(text, place, 13.0, GOLD, Side::Left);
        }
    }

    /// What is known of the camp `building` stands in, if it is the camp itself.
    fn report(&mut self, shown: &Shown, building: &Building, at: Vec2) {
        if building.kind != BuildingKind::Camp {
            return;
        }
        let s = self.scale;
        let world = shown.world;
        let Some(report) = world.knowledge(shown.us).report(building.base) else {
            return;
        };
        let ago = world.seconds() - report.when;
        let when = if ago < 5.0 {
            "now".to_owned()
        } else {
            format!("{} ago", words::while_ago(ago))
        };
        let (title, least) = if report.exact {
            (format!("Counted by a scout, {when}"), "")
        } else {
            (
                format!("Seen from afar, {when}: there are more"),
                "at least ",
            )
        };
        let clan = world.clan(building.tribe);
        let lines = [
            (title, GOLD),
            (
                format!(
                    "{least}{} people, {} of them soldiers and {} children",
                    report.people, report.soldiers, report.children
                ),
                INK,
            ),
            (
                format!("{} guard posts, {} vehicles", report.posts, report.vehicles),
                INK,
            ),
            (
                words::prize(world, shown.us, &world.view(shown.us).prize(building.base)),
                INK,
            ),
            (words::room(world, shown.us, shown.base), INK),
            (clan.lore().fights.to_owned(), GOLD),
            (
                "Ours, once three soldiers stood in it for 15 s and nobody there can fight."
                    .to_owned(),
                FADED,
            ),
        ];
        for (i, (line, ink)) in lines.into_iter().enumerate() {
            let place = at + Vec2::new(14.0, 64.0 + 17.0 * i as f32) * s;
            self.text(&line, place, 14.0, ink, Side::Left);
        }
    }

    fn one_building(&mut self, shown: &Shown, id: BuildingId, at: Vec2, wide: f32) {
        let s = self.scale;
        let world = shown.world;
        let building: &Building = &world.buildings[id.index()];
        let spec = building.kind.spec();
        let ours = building.tribe == shown.us;
        let beside = if !ours {
            world.clan(building.tribe).name().to_owned()
        } else if building.built < 1.0 {
            format!("being built, {:.0}%", building.built * 100.0)
        } else {
            String::new()
        };
        let color = if ours {
            INK
        } else {
            banner(world.clan(building.tribe))
        };
        self.heading(at, spec.name, &beside, color);
        self.text(
            spec.purpose,
            at + Vec2::new(14.0, 42.0) * s,
            14.0,
            INK,
            Side::Left,
        );
        let share = building.health / spec.toughness;
        let bar = at + Vec2::new(wide - 138.0 * s, 15.0 * s);
        self.bar(bar, Vec2::new(124.0, 8.0) * s, share, mood(share));
        if !ours {
            self.report(shown, building, at);
            return;
        }
        if spec.places > 0 {
            let staff = world.staff(id).map(|p| p.id);
            let text = format!(
                "At work: {} ({} places)",
                words::names(world, staff),
                spec.places
            );
            let hint = at + Vec2::new(14.0, 54.0) * s;
            self.hint(hint, Vec2::new(300.0, 18.0) * s, &[words::HOLDS]);
            self.text(
                &text,
                at + Vec2::new(14.0, 62.0) * s,
                14.0,
                FADED,
                Side::Left,
            );
        }
        if let (Some(text), true) = (in_use(world, building), building.is_ready()) {
            let place = at + Vec2::new(14.0, 84.0) * s;
            self.text(&text, place, 14.0, GOLD, Side::Left);
        }
        let key = Vec2::new(150.0, 38.0) * s;
        let gap = 6.0 * s;
        let mut place = at + Vec2::new(14.0, 84.0) * s;
        if building.kind == BuildingKind::Workshop && building.is_ready() {
            if let Some((kind, done)) = building.making {
                let text = format!("Making a {}", kind.build().name.to_lowercase());
                self.text(&text, place + Vec2::Y * 10.0 * s, 15.0, GOLD, Side::Left);
                let bar = place + Vec2::new(130.0, 6.0) * s;
                self.bar(bar, Vec2::new(240.0, 9.0) * s, done, GOLD);
            } else {
                for kind in world.vehicles_for(shown.us) {
                    let build = kind.build();
                    let price = world.price(shown.us, kind);
                    let stock = world.bases[building.base.index()].stock;
                    let able = stock.covers(&price);
                    self.push("", place, key, false, able, Button::Make(id, kind));
                    let middle = place + Vec2::new(key.x / 2.0, 13.0 * s);
                    let ink = if able { INK } else { FADED };
                    let label = format!("Make a {}", build.name.to_lowercase());
                    self.text(&label, middle, 14.0, ink, Side::Middle);
                    let cost = format!(
                        "{:.0} scrap, {:.0} fuel",
                        price[Resource::Scrap],
                        price[Resource::Fuel]
                    );
                    let ink = if able { FADED } else { BAD };
                    self.text(&cost, middle + Vec2::Y * 16.0 * s, 12.0, ink, Side::Middle);
                    let mut lines = vec![build.purpose, "A mechanic has to work here."];
                    if let Some(clan) = kind.owner() {
                        self.outline(place, key, banner(clan));
                        lines.push("Only who has their people can make it.");
                    }
                    self.hint(place, key, &lines);
                    place.x += key.x + gap;
                }
            }
        }
        if building.kind == BuildingKind::Camp {
            let text = "Gather first:";
            self.text(text, place + Vec2::Y * 2.0 * s, 13.0, FADED, Side::Left);
            let focus = world.bases[building.base.index()].focus;
            let key = Vec2::new(100.0, 28.0) * s;
            let choices = [None].into_iter().chain(Resource::ALL.map(Some));
            for (i, good) in choices.enumerate() {
                let label = good.map_or("What lacks", Resource::name);
                let place = place + Vec2::new(i as f32 * (key.x + gap), 14.0 * s);
                let button = Button::Focus(building.base, good);
                self.push(label, place, key, focus == good, true, button);
            }
            self.captives(shown, building.base, at, wide);
        } else {
            let key = Vec2::new(130.0, 26.0) * s;
            let place = at + Vec2::new(wide - key.x - 14.0 * s, 128.0 * s);
            self.push("Tear down", place, key, false, true, Button::Demolish(id));
            let back = if world.ways(shown.us).salvage >= 1.0 {
                "Gives all its scrap back: our people leave nothing behind."
            } else {
                "Gives half its scrap back."
            };
            self.hint(place, key, &[back]);
        }
    }

    /// Who might run from our camp `base` and what there is for them to do, and what else can become of
    /// a camp that is not our only one.
    fn captives(&mut self, shown: &Shown, base: BaseId, at: Vec2, wide: f32) {
        let s = self.scale;
        let world = shown.world;
        if let Some(text) = words::captives(world, base) {
            let place = at + Vec2::new(14.0, 142.0) * s;
            self.text(&text, place, 13.0, GOLD, Side::Left);
            let lines = [
                words::HOLDS,
                "Teach them farmer, miner, mechanic, medic or nurse, or build a mine for them.",
                "Of the others, each soldier who lives here watches three, and anybody else of ours one.",
                "Whom nobody watches may run from here too.",
            ];
            let from = at + Vec2::new(14.0, 133.0) * s;
            self.hint(from, Vec2::new(wide - 28.0 * s, 18.0 * s), &lines);
        }
        if world.next_camp(base).is_none() {
            return;
        }
        if let Some(stake) = world.stake(base) {
            let place = at + Vec2::new(14.0, 62.0) * s;
            self.text(&words::stake(&stake), place, 13.0, INK, Side::Left);
            let lines = [
                "Few captives beside many of our own are not worth the trouble: let them go.",
                "Many are worth a camp, as long as we have a soldier to spare for every three without closed work.",
                "If not, they are better off at home, where all of ours watch them, if there is food for them.",
            ];
            let from = at + Vec2::new(14.0, 53.0) * s;
            self.hint(from, Vec2::new(wide - 28.0 * s, 18.0 * s), &lines);
        }
        let spoils = world.spoils(base);
        let spoils = format!(
            "Our people there carry home what we lack most of {}, as much",
            { words::goods(|good| spoils[good]) }
        );
        let taken = world
            .residents(base)
            .any(|p| p.uprooted > 0.0 && p.is_grown());
        let key = Vec2::new(214.0, 26.0) * s;
        let keys = [
            (
                "Burn it, all go home",
                false,
                "Whoever was taken goes with them, and may run on the way where no soldier of ours is near.",
            ),
            (
                "Burn it, let captives go",
                true,
                "Whoever was taken goes back to their own people. If those are no more, half stay gladly.",
            ),
        ];
        for (i, (label, free, tip)) in keys.into_iter().enumerate() {
            if free && !taken {
                continue;
            }
            let place = at + Vec2::new(14.0 * s + i as f32 * (key.x + 6.0 * s), 155.0 * s);
            self.push(label, place, key, false, true, Button::Burn(base, free));
            let lines = [
                "For a camp that cannot be held: whoever takes it from us gets everybody who lives there.",
                &spoils,
                "as each can bear. The rest stays lying there for whoever comes.",
                tip,
            ];
            self.hint(place, key, &lines);
        }
    }

    /// The list of everybody at the base.
    pub(super) fn everybody(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        let world = shown.world;
        let mut people: Vec<&Person> = world.folk(shown.us).collect();
        let by = |a: &&Person, b: &&Person| match shown.sort {
            Sort::Trouble => worst(world, b).total_cmp(&worst(world, a)),
            Sort::Name => a.name.cmp(&b.name),
            Sort::Trade => (b.profession as u8, b.skill)
                .partial_cmp(&(a.profession as u8, a.skill))
                .unwrap_or(std::cmp::Ordering::Equal),
            Sort::Morale => a.morale.total_cmp(&b.morale),
        };
        people.sort_by(|a, b| by(a, b).then(a.id.cmp(&b.id)));
        const ROWS: usize = 17;
        let row = 24.0 * s;
        let panel = Vec2::new(1002.0 * s, 74.0 * s + row * ROWS as f32);
        let at = Vec2::new(size.x - panel.x - EDGE * s, 62.0 * s);
        self.panel(at, panel);
        self.rect(at, panel, 6.0, Vec4::new(0.012, 0.012, 0.013, 0.7));
        self.text(
            "EVERYBODY",
            at + Vec2::new(14.0, 20.0) * s,
            16.0,
            INK,
            Side::Left,
        );
        let key = Vec2::new(84.0, 24.0) * s;
        self.text(
            "Order by",
            at + Vec2::new(126.0, 20.0) * s,
            13.0,
            FADED,
            Side::Left,
        );
        let sorts = [
            ("Trouble", Sort::Trouble),
            ("Name", Sort::Name),
            ("Profession", Sort::Trade),
            ("Morale", Sort::Morale),
        ];
        for (i, (label, sort)) in sorts.into_iter().enumerate() {
            let place = at + Vec2::new(188.0 + 90.0 * i as f32, 8.0) * s;
            self.push(
                label,
                place,
                key,
                shown.sort == sort,
                true,
                Button::Sort(sort),
            );
        }
        let close = at + Vec2::new(panel.x - 78.0 * s, 8.0 * s);
        self.push(
            "Close",
            close,
            Vec2::new(64.0, 24.0) * s,
            false,
            true,
            Button::People,
        );
        // Name, trade, five needs, what they do, what troubles them; then the attributes.
        let columns = [30.0, 140.0, 448.0, 490.0, 532.0, 574.0, 616.0, 664.0, 832.0];
        let gift = |i: usize| 274.0 + 32.0 * i as f32;
        for (i, attribute) in Attribute::ALL.into_iter().enumerate() {
            let place = at + Vec2::new(gift(i), 47.0) * s;
            let name = attribute.short();
            self.text(name, place, 12.0, FADED, Side::Right);
            let from = place - Vec2::new(26.0, 9.0) * s;
            let lines = [attribute.name(), attribute.purpose(), "100 is usual."];
            self.hint(from, Vec2::new(30.0, 18.0) * s, &lines);
        }
        let titles = [
            "Name",
            "Profession",
            "Food",
            "Water",
            "Rest",
            "Health",
            "Morale",
            "Now",
            "Trouble",
        ];
        for (x, title) in columns.into_iter().zip(titles) {
            let place = at + Vec2::new(x, 47.0) * s;
            self.text(title, place, 12.0, FADED, Side::Left);
        }
        let first = shown.scroll.min(people.len().saturating_sub(ROWS));
        for (i, person) in people.iter().skip(first).take(ROWS).enumerate() {
            let line = at + Vec2::new(6.0 * s, 58.0 * s + i as f32 * row);
            let wide = Vec2::new(panel.x - 12.0 * s, row - 2.0 * s);
            let chosen = shown.selection.units.contains(&Unit::Person(person.id));
            if chosen || self.is_over(line, wide) {
                self.rect(line, wide, 3.0, LIT);
            }
            self.click(line, wide, Button::Pick(person.id));
            let y = line.y + row / 2.0 - 1.0 * s;
            let put = |x: f32| Vec2::new(at.x + x * s, y);
            let (mark, color) = sex_mark(person);
            self.text(mark, put(18.0), 13.0, color, Side::Middle);
            let name = self.fitted(&person.name, 14.0, 106.0 * s);
            self.text(&name, put(columns[0]), 14.0, INK, Side::Left);
            let lines = words::descent(world, person);
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            self.hint(line, Vec2::new(136.0 * s, wide.y), &lines);
            for (i, attribute) in Attribute::ALL.into_iter().enumerate() {
                let value = person.attributes[attribute];
                let ink = match value {
                    v if v > 1.15 => GOLD,
                    v if v < 0.85 => FADED,
                    _ => INK,
                };
                self.text(&figure(value), put(gift(i)), 13.0, ink, Side::Right);
            }
            let trade = match (person.training, person.profession) {
                (Some(training), _) => format!("learns {}", training.to.name().to_lowercase()),
                _ if !person.is_grown() => words::who(person),
                (None, Profession::Hand) => "none".into(),
                (None, trade) => format!("{} {:.0}%", trade.name(), person.skill * 100.0),
            };
            let ink = if person.training.is_some() { GOLD } else { INK };
            self.text(&trade, put(columns[1]), 14.0, ink, Side::Left);
            if person.carrying.is_some() {
                self.dot(put(columns[1] - 9.0), 6.0, GOLD);
            }
            for (need, (_, share)) in needs(person).into_iter().enumerate() {
                let place = put(columns[2 + need]) - Vec2::Y * 4.0 * s;
                self.bar(place, Vec2::new(38.0, 8.0) * s, share, mood(share));
            }
            let now = words::doing(world, person);
            let now = self.fitted(&now, 13.0, 160.0 * s);
            let ink = if person.down.is_some() { BAD } else { INK };
            self.text(&now, put(columns[7]), 13.0, ink, Side::Left);
            let troubles = words::troubles(world, person).join(", ");
            let troubles = self.fitted(&troubles, 13.0, 160.0 * s);
            let ink = if is_idle(person) || person.morale < 0.4 {
                BAD
            } else {
                GOLD
            };
            self.text(&troubles, put(columns[8]), 13.0, ink, Side::Left);
        }
        if people.len() > ROWS {
            let track = Vec2::new(at.x + panel.x - 5.0 * s, at.y + 58.0 * s);
            let high = row * ROWS as f32;
            let share = ROWS as f32 / people.len() as f32;
            let from = high * first as f32 / people.len() as f32;
            let knob = Vec2::new(3.0 * s, high * share);
            self.rect(track + Vec2::Y * from, knob, 1.5, FADED);
        }
        let lost: Vec<String> = world
            .people
            .iter()
            .filter(|p| p.tribe == shown.us)
            .filter_map(|p| match p.fate {
                dustline_sim::people::Fate::Dead(why) => {
                    Some(format!("{} {}", p.name, words::cause(why)))
                }
                dustline_sim::people::Fate::Left => Some(format!("{} left", p.name)),
                dustline_sim::people::Fate::Here => None,
            })
            .collect();
        if let Some(last) = lost.last() {
            let text = format!("{} are gone; the last: {last}", lost.len());
            let place = at + Vec2::new(14.0 * s, panel.y - 9.0 * s);
            self.text(&text, place, 12.0, FADED, Side::Left);
        }
    }

    pub(super) fn help(&mut self, shown: &Shown, size: Vec2) {
        let s = self.scale;
        // Nothing behind it can be clicked.
        self.rect(Vec2::ZERO, size, 0.0, Vec4::new(0.0, 0.0, 0.0, 0.45));
        self.click(Vec2::ZERO, size, Button::Panel);
        let panel = Vec2::new(820.0, 560.0) * s;
        let at = ((size - panel) / 2.0).round();
        self.panel(at, panel);
        self.rect(at, panel, 6.0, Vec4::new(0.012, 0.012, 0.013, 0.8));
        self.text(
            "DUSTLINE",
            at + Vec2::new(24.0, 32.0) * s,
            28.0,
            GOLD,
            Side::Left,
        );
        let intro = [
            "Lead your tribe through a wasteland that cannot feed them all. Beat the fighters of the other tribes and",
            "take their camps, or burn them, before they take yours. Your people are all you have: keep them alive.",
        ];
        for (i, line) in intro.iter().enumerate() {
            let place = at + Vec2::new(24.0, 64.0 + 20.0 * i as f32) * s;
            self.text(line, place, 15.0, INK, Side::Left);
        }
        let columns: [(&str, &[(&str, &str)]); 2] = [
            (
                "HOW TO LIVE",
                &[
                    ("Teach", "+ beside a profession shows who suits it"),
                    (
                        "Choose well",
                        "a second profession costs four times as much",
                    ),
                    ("Build", "greenhouses, shelters, then a barracks"),
                    ("Gather", "people without a profession do it themselves"),
                    ("Haul", "the near site runs dry after some minutes:"),
                    ("", "a truck hauls from others, or founds"),
                    ("", "a second base there"),
                    ("Look", "a scout finds the sites and the others"),
                    ("Fight", "raiders come after about five minutes"),
                    ("Grow", "couples with food, beds and peace have children"),
                ],
            ),
            (
                "HOW TO COMMAND",
                &[
                    ("Left click, drag", "select people and vehicles"),
                    ("Right click", "go there, attack, board, haul"),
                    ("Ctrl + right click", "go without stopping to fight"),
                    ("G  B", "guard a place; fall back to a camp"),
                    ("F", "select all soldiers"),
                    ("Shift + 1 to 9", "make a squad; the number selects it"),
                    ("W A S D, edges", "move the camera"),
                    ("Q E, middle drag", "turn it; the wheel zooms"),
                    ("Space , .", "pause, slower, faster"),
                    ("P  I  C", "everybody, next idle, look home"),
                ],
            ),
        ];
        for (i, (title, lines)) in columns.into_iter().enumerate() {
            let x = 24.0 + 396.0 * i as f32;
            self.text(title, at + Vec2::new(x, 122.0) * s, 14.0, FADED, Side::Left);
            for (j, (key, text)) in lines.iter().enumerate() {
                let y = 148.0 + 24.0 * j as f32;
                self.text(key, at + Vec2::new(x, y) * s, 15.0, GOLD, Side::Left);
                let beside = if i == 0 { 92.0 } else { 128.0 };
                self.text(
                    text,
                    at + Vec2::new(x + beside, y) * s,
                    14.0,
                    INK,
                    Side::Left,
                );
            }
        }
        for (i, setting) in Setting::ALL.into_iter().enumerate() {
            let place = at
                + Vec2::new(
                    24.0 + (panel.x / s - 48.0) / Setting::ALL.len() as f32 * i as f32,
                    404.0,
                ) * s;
            self.text(setting.title(), place, 14.0, FADED, Side::Left);
            let key = Vec2::splat(28.0 * s);
            let less = place + Vec2::new(0.0, 14.0 * s);
            let more = less + Vec2::X * 100.0 * s;
            self.push("−", less, key, false, true, Button::Step(setting, -1));
            self.push("+", more, key, false, true, Button::Step(setting, 1));
            let value = format!("{}%", shown.settings.percent(setting));
            let middle = (less + more + key) / 2.0;
            self.text(&value, middle, 15.0, INK, Side::Middle);
        }
        let begun = shown.world.tick > 0;
        let label = if begun { "Go on" } else { "Lead them" };
        let key = Vec2::new(200.0, 42.0) * s;
        let y = at.y + panel.y - 60.0 * s;
        self.push(
            label,
            Vec2::new(at.x + 24.0 * s, y),
            key,
            true,
            true,
            Button::Help,
        );
        let place = Vec2::new(at.x + 240.0 * s, y);
        self.push("Save and leave", place, key, false, true, Button::ToMenu);
        if begun {
            let place = Vec2::new(at.x + 456.0 * s, y);
            self.push(
                "Start this one over",
                place,
                key,
                false,
                true,
                Button::Restart,
            );
        }
        let seed = format!("Land {}", shown.world.setup.seed);
        let place = Vec2::new(at.x + panel.x - 24.0 * s, y + key.y / 2.0);
        self.text(&seed, place, 13.0, FADED, Side::Right);
    }
}

/// What a building that only one people has is doing just now.
fn in_use(world: &World, building: &Building) -> Option<String> {
    let tribe = building.tribe;
    Some(match building.kind {
        BuildingKind::LanternHouse => {
            let young = world.residents(building.base).filter(|p| !p.is_grown());
            let learners = young.filter_map(|p| Some((p, p.training?.to)));
            let names: Vec<String> = learners
                .map(|(p, to)| format!("{} ({})", p.name, to.name().to_lowercase()))
                .collect();
            match names.len() {
                0 => "No child of ten or older learns here now".to_owned(),
                n if n > 3 => format!(
                    "{n} children learn here: {} and more",
                    names[..3].join(", ")
                ),
                _ => format!("Learning here: {}", names.join(", ")),
            }
        }
        BuildingKind::DeepWell => {
            let left = world.tribes[tribe.index()].groundwater;
            format!("{left:.0} water left in the ground")
        }
        _ => return None,
    })
}
