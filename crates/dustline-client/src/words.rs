//! What the panels say about people and vehicles: what they do, and what troubles them.

use dustline_sim::command::Order;
use dustline_sim::people::Cause;
use dustline_sim::vehicle::Leg;
use dustline_sim::{Person, PersonId, Resource, Source, Target, Task, Unit, Vehicle, World};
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
            format!("Treating {}", world.people[patient.index()].name)
        }
        Task::Guard => "On watch".into(),
        Task::March => match person.order {
            Some(order) => ordered(world, order),
            None => "Marching".into(),
        },
        Task::Fight => "Fighting".into(),
        Task::Flee => "Running from the enemy".into(),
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
        Order::Hold => "Holding".into(),
        Order::Escort { unit } => format!("Escorting {}", unit_name(world, unit)),
        Order::Man { .. } => "Manning a vehicle".into(),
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
            Source::Site(site) if world.sites[site as usize].far => "the far site",
            Source::Site(_) => "the near site",
            Source::Base(_) => "the other base",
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
