//! What the panels say about people and vehicles: what they do, and what troubles them.

use dustline_sim::command::Order;
use dustline_sim::people::Cause;
use dustline_sim::vehicle::Leg;
use dustline_sim::{Attribute, Gift};
use dustline_sim::{
    Person, PersonId, Profession, Resource, Sex, Source, Target, Task, TribeId, Unit, Vehicle,
    World,
};
use render_engine::glam::Vec2;

fn unit_name(world: &World, unit: Unit) -> String {
    match unit {
        Unit::Person(id) => world.people[id.index()].name.clone(),
        Unit::Vehicle(id) => {
            let kind = world.vehicles[id.index()].kind;
            format!("the {}", kind.build().name.to_lowercase())
        }
    }
}

/// A length of time as somebody would say it.
pub fn while_ago(seconds: f32) -> String {
    if seconds < 90.0 {
        format!("{seconds:.0} s")
    } else {
        format!("{:.0} min", seconds / 60.0)
    }
}

/// Where `at` lies from the middle of the land; north is up on the map.
fn quarter(at: Vec2) -> &'static str {
    const QUARTERS: [&str; 8] = [
        "eastern",
        "south-eastern",
        "southern",
        "south-western",
        "western",
        "north-western",
        "northern",
        "north-eastern",
    ];
    let eighth = (at.y.atan2(at.x) / std::f32::consts::FRAC_PI_4).round() as i32;
    QUARTERS[eighth.rem_euclid(8) as usize]
}

/// What `site` is called: with the quarter it lies in where there are several of its kind.
pub fn site(world: &World, site: u32) -> String {
    let this = &world.sites[site as usize];
    let alike = world.sites.iter().filter(|s| s.kind == this.kind).count();
    if alike > 1 {
        format!("the {} {}", quarter(this.at), this.kind.name())
    } else {
        format!("the {}", this.kind.name())
    }
}

/// Which people `tribe` is, as far as `us` know.
pub fn people(world: &World, us: TribeId, tribe: TribeId) -> &'static str {
    let clan = world.view(us).clan(tribe);
    clan.map_or("strangers", dustline_sim::Clan::name)
}

/// What is special about `clan` when somebody learns `trade`.
pub fn lesson(clan: dustline_sim::Clan, trade: Profession) -> Option<&'static str> {
    let ways = clan.ways();
    if trade.is_armed() && ways.bear_arms.len() < Sex::ALL.len() {
        Some("Only the men of our people bear arms.")
    } else if trade == Profession::Scout && ways.armed_scouts {
        Some("Our scouts carry rifles, and train twice as long to be masters.")
    } else if ways.schooling > 1.0 {
        Some("Our people train almost twice as long, and begin half masters.")
    } else if trade == Profession::Farmer && ways.farming > 1.0 {
        Some("Our farmers grow almost a third more than others.")
    } else if trade == Profession::Farmer && ways.farming < 1.0 {
        Some("Our farmers grow a quarter less than others.")
    } else {
        None
    }
}

/// Where `at` is, by the camp or the site beside it.
pub fn whereabouts(world: &World, us: TribeId, at: Vec2) -> String {
    let ours = world.bases_of(us).map(|base| (base.at, us));
    let theirs = world.view(us).camps().map(|camp| (camp.at, camp.tribe));
    let camps = ours.chain(theirs);
    let camp = camps.min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)));
    if let Some((_, tribe)) = camp.filter(|camp| camp.0.distance(at) < 55.0) {
        return format!("at the camp of the {}", people(world, us, tribe));
    }
    beside(world, at)
}

/// Where `at` is, by the site beside it.
pub fn beside(world: &World, at: Vec2) -> String {
    let near = |i: &u32| world.sites[*i as usize].at.distance(at);
    let nearest = (0..world.sites.len() as u32).min_by(|a, b| near(a).total_cmp(&near(b)));
    match nearest.filter(|site| near(site) < 60.0) {
        Some(nearest) => format!("at {}", site(world, nearest)),
        None => "in the open".into(),
    }
}

/// What somebody does now, as a few words.
pub fn doing(world: &World, person: &Person) -> String {
    if person.down.is_some() {
        return "Bleeding on the ground".into();
    }
    let still = person.velocity == Vec2::ZERO;
    if let Some(training) = person.training
        && matches!(person.task, Task::Learn { .. } | Task::Idle)
    {
        let left = training.left.ceil();
        let trade = training.to.name().to_lowercase();
        return format!("Learning to be a {trade}, {left:.0} s left");
    }
    match person.task {
        Task::Idle if !person.is_grown() => "Playing".into(),
        Task::Idle => "Idle".into(),
        Task::Supper if still => "Eating and drinking".into(),
        Task::Supper => "Going to eat and drink".into(),
        Task::Rest { bed: Some(_) } if still => "Asleep in a bed".into(),
        Task::Rest { .. } if still => "Asleep on the ground".into(),
        Task::Rest { .. } => "Going to sleep".into(),
        Task::Gather { deposit, .. } => {
            let good = world.deposits[deposit.index()].good.name().to_lowercase();
            if still {
                format!("Gathering {good}")
            } else {
                format!("Going to gather {good}")
            }
        }
        Task::Deliver => person.load.map_or("Going home".into(), |(good, _)| {
            format!("Carrying {} home", good.name().to_lowercase())
        }),
        Task::Work { building, .. } => {
            let name = world.buildings[building.index()].kind.spec().name;
            let name = name.to_lowercase();
            if still {
                format!("Working in the {name}")
            } else {
                format!("Going to work in the {name}")
            }
        }
        Task::Build { building } => {
            let building = &world.buildings[building.index()];
            let what = if building.built < 1.0 {
                "Building"
            } else {
                "Mending"
            };
            format!("{what} a {}", building.kind.spec().name.to_lowercase())
        }
        Task::Learn { .. } => "Learning".into(),
        Task::Board { .. } => "Going to a vehicle".into(),
        Task::Ride => "In a vehicle".into(),
        Task::Treat { patient, .. } => {
            let patient = &world.people[patient.index()];
            format!("Treating {}", patient.name)
        }
        Task::Guard => "On watch".into(),
        Task::March => match person.order {
            Some(order) => ordered(world, order),
            None => "Marching".into(),
        },
        Task::Fight => "Fighting".into(),
        Task::Flee => "Running from the enemy".into(),
        Task::Hide { .. } if person.is_infant() => "In the arms of the tribe".into(),
        Task::Hide { .. } => "Hiding indoors".into(),
        Task::Scout { unknown: true, .. } => "Exploring unknown land".into(),
        Task::Scout { to, .. } => {
            let place = whereabouts(world, person.tribe, to);
            format!("Having a look {place}")
        }
        Task::Leave => "Leaving the tribe".into(),
    }
}

fn ordered(world: &World, order: Order) -> String {
    match order {
        Order::Go { engage: true, .. } => "Advancing".into(),
        Order::Go { .. } => "Moving".into(),
        Order::Attack { target } => match target {
            Target::Person(id) => format!("Attacking {}", world.people[id.index()].name),
            Target::Vehicle(id) => {
                let kind = world.vehicles[id.index()].kind;
                format!("Attacking a {}", kind.build().name.to_lowercase())
            }
            Target::Building(id) => {
                let kind = world.buildings[id.index()].kind;
                format!("Attacking a {}", kind.spec().name.to_lowercase())
            }
        },
        Order::Guard { at } => format!("On guard {}", beside(world, at)),
        Order::Home => "Falling back".into(),
        Order::Escort { unit } => format!("Escorting {}", unit_name(world, unit)),
        Order::Man { .. } => "Manning a vehicle".into(),
    }
}

/// What somebody is called by sex and age.
pub fn who(person: &Person) -> String {
    let years = person.years as u32;
    match (person.sex, person.is_grown(), years) {
        (sex, true, _) => sex.name().to_owned(),
        (Sex::Woman, _, 0) => "baby girl".to_owned(),
        (Sex::Man, _, 0) => "baby boy".to_owned(),
        (Sex::Woman, ..) => format!("girl of {years}"),
        (Sex::Man, ..) => format!("boy of {years}"),
    }
}

/// The people closest to somebody: a partner, or the parents, and children not yet grown.
pub fn family(world: &World, person: &Person) -> Option<String> {
    let first = |id: PersonId| {
        let person = &world.people[id.index()];
        person
            .is_here()
            .then(|| person.name.split(' ').next().unwrap_or("").to_owned())
    };
    let mut parts = Vec::new();
    if let Some(partner) = person.partner.and_then(first) {
        parts.push(format!("with {partner}"));
    } else if person.is_single() {
        parts.push("single".into());
    }
    if let (Some(parents), false) = (person.parents, person.is_grown()) {
        let alive: Vec<String> = parents.into_iter().filter_map(first).collect();
        parts.push(if alive.is_empty() {
            "an orphan".to_owned()
        } else {
            format!("child of {}", alive.join(" and "))
        });
    }
    let children = world.folk(person.tribe).filter(|p| {
        !p.is_grown()
            && p.parents
                .is_some_and(|parents| parents.contains(&person.id))
    });
    match children.count() {
        0 => {}
        1 => parts.push("one child".into()),
        n => parts.push(format!("{n} children")),
    }
    if let Some(carrying) = person.carrying {
        let left = (1.0 - carrying.done) * dustline_sim::family::PREGNANCY;
        let risk = world.birth_risk(person) * 100.0;
        parts.push(format!("expects a child in {left:.0} s, risk {risk:.0}%"));
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// What is said of work from which nobody runs, and of the other.
pub const HOLDS: &str = "Closed work: whoever was taken from their people cannot run from here.";
pub const OPEN: &str = "Open work: whoever was taken from their people may run away.";

/// Whether the unwilling can run from the work of a `trade`.
pub const fn holds(trade: Profession) -> &'static str {
    if trade.is_closed() { HOLDS } else { OPEN }
}

/// How likely somebody who was taken from their people runs away, and when that is over.
pub fn flight(person: &Person) -> Option<String> {
    let risk = (person.flight_risk() * 100.0).ceil();
    (risk > 0.0 && person.is_grown()).then(|| {
        let over = while_ago(person.settles_in());
        if person.kept {
            format!("kept in: {risk:.0}% a day would run, none in {over}")
        } else {
            format!("may run, {risk:.0}% a day outside, none in {over}")
        }
    })
}

/// What taking a camp would bring.
pub fn prize(world: &World, us: TribeId, prize: &dustline_sim::sight::Prize) -> String {
    let ours = own_grown(world, us);
    let least = if prize.counted { "" } else { "at least " };
    format!(
        "It would bring {least}{} who do not fight (we are {ours}) and {} children, closed work for {}, and {:.0} to dig for",
        prize.grown, prize.children, prize.places, prize.seam
    )
}

/// Whether there is work for captives at our camp `base`, and food for them.
pub fn room(world: &World, us: TribeId, base: dustline_sim::BaseId) -> String {
    let (free, _) = world.closed_places(base);
    let stock = &world.bases[base.index()].stock;
    let eat = world.folk(us).count() as f32 * 1.2;
    let days = stock[Resource::Water].min(stock[Resource::Food]) / eat.max(1.0);
    format!("At home: closed work for {free} more, food and water for {days:.0} days")
}

/// How many grown people belong to `us`, without those who might run.
fn own_grown(world: &World, us: TribeId) -> usize {
    let own = world.folk(us).filter(|p| p.uprooted <= 0.0);
    own.filter(|p| p.is_grown()).count()
}

/// What awaits those taken at our camp `base` where they would go if it burns, and who would stay if they
/// were let go.
pub fn stake(stake: &dustline_sim::custody::Stake) -> String {
    let stay = if stake.homeless {
        "Their people are no more: let go, about half would stay"
    } else {
        "Let go, all go back to their people"
    };
    format!(
        "At home: food and water for {:.0} days with them, closed work for {}, {} free beds. {stay}",
        stake.days, stake.places, stake.beds
    )
}

/// How many of `base` might run, and how many places there are from which they cannot.
pub fn captives(world: &World, base: dustline_sim::BaseId) -> Option<String> {
    let taken = world.residents(base);
    let taken: Vec<&Person> = taken.filter(|p| p.uprooted > 0.0 && p.is_grown()).collect();
    let most = taken
        .iter()
        .max_by(|a, b| a.uprooted.total_cmp(&b.uprooted))?;
    let (free, _) = world.closed_places(base);
    let watch = world.watch_over(base);
    let watched = match watch.loose {
        0 => "all watched".to_owned(),
        loose => format!("{loose} of them nobody watches"),
    };
    Some(format!(
        "{} taken people beside {} of our own; {} have no closed work, {watched}; places for {free} more; all settled in {}",
        taken.len(),
        own_grown(world, world.bases[base.index()].tribe),
        watch.idle,
        while_ago(most.settles_in())
    ))
}

/// Whom somebody has an attribute from.
pub fn heir(world: &World, person: &Person, attribute: Attribute) -> Option<String> {
    let (gifts, [mother, father]) = (person.gifts?, person.parents?);
    let from = |what: &str, id: PersonId| {
        let parent = &world.people[id.index()];
        let had = parent.attributes[attribute] * 100.0;
        format!("From {}, the {what}, who has {had:.0}.", parent.name)
    };
    Some(match gifts[attribute as usize] {
        Gift::Mother => from("mother", mother),
        Gift::Father => from("father", father),
        Gift::Own => "From neither parent.".into(),
    })
}

/// Who somebody's parents are and what they have from whom, in a few lines.
pub fn descent(world: &World, person: &Person) -> Vec<String> {
    let (Some(gifts), Some(parents)) = (person.gifts, person.parents) else {
        return vec!["Came as a grown person.".into()];
    };
    let of = |gift: Gift| {
        let all = Attribute::ALL.into_iter();
        let all = all.filter(|a| gifts[*a as usize] == gift);
        let names: Vec<_> = all.map(Attribute::name).collect();
        (!names.is_empty()).then(|| names.join(", ").to_lowercase())
    };
    let handed = [Gift::Mother, Gift::Father].into_iter().zip(parents);
    let mut lines: Vec<String> = handed
        .map(|(gift, id)| {
            let parent = &world.people[id.index()];
            let what = of(gift).unwrap_or_else(|| "nothing".into());
            format!("From {} {}: {what}", words_for(gift), parent.name)
        })
        .collect();
    lines.extend(of(Gift::Own).map(|what| format!("From neither: {what}")));
    if person.is_nursed() {
        let share = (person.nursed / dustline_sim::family::GROWN * 100.0).min(100.0);
        lines.push(format!(
            "{share:.0}% of childhood with a nurse, who brings out the better of the two"
        ));
    }
    lines
}

fn words_for(gift: Gift) -> &'static str {
    match gift {
        Gift::Mother => "mother",
        _ => "father",
    }
}

/// How well somebody would do the work of a trade, as how many times what is usual.
pub fn gift(person: &Person, trade: Profession) -> String {
    format!("×{:.1}", person.attributes.gift(trade))
}

/// What somebody is best made for, but for `trade`: the two best.
pub fn callings(person: &Person, but: Option<Profession>) -> String {
    let mut all: Vec<Profession> = Profession::TRADES.to_vec();
    all.retain(|trade| Some(*trade) != but);
    let gift = |trade: &Profession| person.attributes.gift(*trade);
    all.sort_by(|a, b| gift(b).total_cmp(&gift(a)));
    let two = all[..2].iter();
    let two: Vec<String> = two
        .map(|trade| {
            format!(
                "{} {}",
                trade.name().to_lowercase(),
                self::gift(person, *trade)
            )
        })
        .collect();
    two.join(", ")
}

/// Why somebody bled to death: whether the tribe has a medic at all, and one near.
pub fn unattended(world: &World, person: &Person) -> &'static str {
    let mut medics = world
        .folk(person.tribe)
        .filter(|p| p.profession == Profession::Medic && p.is_up())
        .peekable();
    if medics.peek().is_none() {
        ": we have no medic"
    } else if medics.all(|p| p.spot().distance(person.spot()) > 40.0) {
        ": no medic was near"
    } else {
        ""
    }
}

/// What a trade would be good for here and now, if there is something to say.
pub fn need(
    world: &World,
    us: TribeId,
    base: dustline_sim::BaseId,
    trade: Profession,
) -> Option<String> {
    let tribe = &world.tribes[us.index()];
    let count = |trade: Profession| world.folk(us).filter(|p| p.profession == trade).count();
    let home = world.bases[base.index()].at;
    match trade {
        Profession::Medic if tribe.saved + tribe.bled > 0 => Some(format!(
            "Medics saved {} of ours so far; {} bled to death.",
            tribe.saved, tribe.bled
        )),
        Profession::Nurse => {
            let children = world.residents(base).filter(|p| !p.is_grown()).count();
            let cared = world.bases[base.index()].reared.abs() * 100.0;
            (children > 0)
                .then(|| format!("{children} children here, {cared:.0}% of them looked after."))
        }
        Profession::Scavenger => {
            let view = world.view(us);
            let wrecks = world
                .deposits
                .iter()
                .filter(|d| d.is_wreck() && d.at.distance(home) < dustline_sim::world::FORAY);
            let scrap: f32 = wrecks.map(|d| view.left_of(d.id)).sum();
            Some(format!(
                "{scrap:.0} scrap lies in wrecks and on battlefields within reach."
            ))
        }
        Profession::Marksman => {
            let guns = world
                .view(us)
                .foes()
                .filter(|s| matches!(s.unit, Unit::Vehicle(_)) && s.power > 0.0);
            let guns = guns.count();
            (guns > 0).then(|| {
                format!("{guns} of their guns on wheels seen: a marksman hits the gunner.")
            })
        }
        Profession::Miner => {
            let seam = world.bases[base.index()].seam;
            Some(format!(
                "{seam:.0} water, scrap and fuel in all are left under this camp."
            ))
        }
        Profession::Driver => {
            let all = world.vehicles_of(us).count();
            Some(format!(
                "{all} vehicles and {} drivers.",
                count(Profession::Driver)
            ))
        }
        Profession::Farmer => {
            let people = world.folk(us).count();
            Some(format!(
                "{people} mouths and {} farmers.",
                count(Profession::Farmer)
            ))
        }
        Profession::Soldier => {
            let women = || {
                world
                    .folk(us)
                    .filter(|p| p.sex == Sex::Woman && p.is_grown())
            };
            let armed = women().filter(|p| p.profession.is_armed()).count();
            Some(format!(
                "{} women could have children, {armed} of them bear arms.",
                women().count()
            ))
        }
        Profession::Mechanic => Some(match world.plates_cost(us) {
            Some(price) => {
                format!("A set of plates costs us {price:.0} scrap; better hands waste less.")
            }
            None => {
                "Without a mechanic and a workshop: no plates, no vehicles, nothing mended.".into()
            }
        }),
        _ => None,
    }
}

/// Everything that troubles somebody, the worst first.
pub fn troubles(world: &World, person: &Person) -> Vec<String> {
    let grief = world.tribes[person.tribe.index()].grief;
    let mut all: Vec<String> = person
        .grievances(grief)
        .iter()
        .map(|(what, _)| what.to_string())
        .collect();
    if let Some(risk) = flight(person) {
        all.insert(0, risk);
    }
    if let Some(lack) = person.lack {
        all.push(lack.to_string());
    }
    all
}

pub fn driving(world: &World, vehicle: &Vehicle) -> String {
    if let Some(halt) = vehicle.halt {
        let mut text = halt.to_string();
        if let Some(first) = text.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        return text;
    }
    if let Some(founding) = vehicle.founding {
        return if !founding.loaded {
            "Loading the goods for a new base".into()
        } else if founding.unpacked > 0.0 {
            "Setting the new camp up".into()
        } else {
            "Carrying a new camp".into()
        };
    }
    if let Some((route, leg)) = vehicle.route {
        let from = match route.from {
            Source::Site(site) => self::site(world, site),
            Source::Base(_) => "the other base".into(),
        };
        return match leg {
            Leg::Fetch if vehicle.speed.abs() > 0.5 => format!("Driving to {from}"),
            Leg::Fetch => format!("Loading at {from}"),
            Leg::Bring if vehicle.speed.abs() > 0.5 => "Bringing the goods home".into(),
            Leg::Bring => "Unloading".into(),
        };
    }
    vehicle
        .order
        .map_or("Parked".into(), |order| ordered(world, order))
}

pub fn cause(cause: Cause) -> &'static str {
    match cause {
        Cause::Hunger => "starved",
        Cause::Thirst => "died of thirst",
        Cause::Sickness => "died of an illness",
        Cause::Wounds => "died of wounds",
        Cause::Ruins => "was lost when the building fell",
    }
}

/// A short list like `12 Water, 3 Scrap`.
pub fn goods(amounts: impl Fn(Resource) -> f32) -> String {
    let parts: Vec<String> = Resource::ALL
        .into_iter()
        .filter(|good| amounts(*good) >= 0.5)
        .map(|good| format!("{:.0} {}", amounts(good), good.name().to_lowercase()))
        .collect();
    if parts.is_empty() {
        "nothing".into()
    } else {
        parts.join(", ")
    }
}

/// The names of a few people.
pub fn names(world: &World, people: impl Iterator<Item = PersonId>) -> String {
    let names: Vec<&str> = people
        .map(|id| world.people[id.index()].name.as_str())
        .collect();
    match names.len() {
        0 => "nobody".into(),
        1..=3 => names.join(", "),
        n => format!("{} and {} more", names[..2].join(", "), n - 2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dustline_sim::land::LandSize;
    use dustline_sim::{Difficulty, Setup};

    #[test]
    fn no_two_sites_are_called_the_same() {
        for (land, rivals) in [
            (LandSize::Small, 1),
            (LandSize::Medium, 2),
            (LandSize::Large, 2),
            (LandSize::Large, 4),
        ] {
            for seed in 0..12 {
                let world = World::new(&Setup::against(seed, land, rivals, Difficulty::Easy));
                let mut names: Vec<_> = (0..world.sites.len() as u32)
                    .filter(|i| world.sites[*i as usize].is_contested())
                    .map(|i| site(&world, i))
                    .collect();
                let all = names.len();
                names.sort();
                names.dedup();
                assert_eq!(
                    names.len(),
                    all,
                    "{land:?}, {rivals}, seed {seed}: {names:?}"
                );
            }
        }
        assert_eq!(quarter(Vec2::new(0.0, -9.0)), "northern");
        assert_eq!(quarter(Vec2::new(9.0, 9.0)), "south-eastern");
    }
}
