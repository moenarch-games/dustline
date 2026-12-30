//! What everybody does, as a movement: from the task, the way and the aim of a person of the
//! simulation follows which clips their figure plays and how one passes into the next. Figures move
//! only as the simulation's time does, and their feet only as far as they get.

use super::kit::LIMBS;
use super::library::{Age, Figure};
use super::moves::{Body, Build, CHEST, HELD, Moves, Pose};
use dustline_sim::combat::BLOW;
use dustline_sim::land::{bearing, half_turn};
use dustline_sim::people::Fate;
use dustline_sim::{BuildingKind, Person, Profession, Resource, Sex, TICK, Task, World as Sim};
use render_engine::glam::{Mat4, Quat, Vec2, Vec3};
use render_engine::world::{SkinId, World};
use std::collections::HashMap;

/// Seconds in which one movement passes into the next.
const BLEND: f32 = 0.28;
/// How quickly somebody turns to where they go or look (per second).
const TURNS: f32 = 9.0;
/// How far the chest turns on the hips towards a target.
const TWIST: f32 = 1.25;
/// Metres a second below which nobody takes a step.
const STILL: f32 = 0.12;
/// How high above the feet the seat of a riding figure is.
const SEAT: f32 = 0.52;

/// What the legs do.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Legs {
    /// They walk or run as fast as the figure goes, in one of its ways of walking.
    Go(&'static str),
    /// They are where this clip has them at these seconds of it.
    Stay(&'static str, f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Act {
    legs: Legs,
    /// What the upper body does instead, at these seconds of it.
    upper: Option<(&'static str, f32)>,
    /// How far the shot goes through the shoulder, which fades within one [`Act`].
    fired: Option<(&'static str, f32, f32)>,
}

impl Act {
    const fn stay(clip: &'static str, at: f32) -> Self {
        Self {
            legs: Legs::Stay(clip, at),
            upper: None,
            fired: None,
        }
    }

    const fn go(way: &'static str) -> Self {
        Self {
            legs: Legs::Go(way),
            upper: None,
            fired: None,
        }
    }

    const fn with(mut self, clip: &'static str, at: f32) -> Self {
        self.upper = Some((clip, at));
        self
    }

    /// Which clips it takes; the next act with others is passed into.
    fn clips(&self) -> (&'static str, &'static str) {
        let legs = match self.legs {
            Legs::Go(way) => way,
            Legs::Stay(clip, _) => clip,
        };
        (legs, self.upper.map_or("", |(clip, _)| clip))
    }
}

/// Somebody's figure.
struct Actor {
    skin: SkinId,
    pose: Pose,
    /// The pose the present act began in.
    from: Pose,
    clips: (&'static str, &'static str),
    /// Seconds of the match at which the act began.
    began: f32,
    /// Strides taken.
    phase: f32,
    at: Vec3,
    speed: f32,
    yaw: f32,
    twist: f32,
    health: f32,
    /// When they were last hurt, fell, and got up again.
    hurt: f32,
    fell: Option<f32>,
    rose: f32,
    /// How flat they lie.
    lies: f32,
    seen: u64,
}

/// Where a figure is and how it is drawn there.
pub struct Placed {
    pub feet: Vec3,
    pub facing: f32,
    pub size: f32,
    /// The ground's normal under the feet.
    pub ground: Vec3,
    /// On a vehicle: where the seat is, and whether they drive it.
    pub seat: Option<(Mat4, bool)>,
    /// Seconds since the death, for the dead.
    pub dead: Option<f32>,
    /// How much of a shot's recoil the player wants to see, and how far it goes now.
    pub recoil: (f32, f32),
}

pub struct Shown {
    pub skin: SkinId,
    pub place: Mat4,
    pub palette: [Mat4; LIMBS.len()],
    /// Where the right fist is in the figure, and whether it holds a pistol now.
    pub fist: Mat4,
    pub pistol: bool,
}

/// See the module.
#[derive(Default)]
pub struct Folk {
    actors: HashMap<u32, Actor>,
    now: f32,
    by: f32,
    frame: u64,
}

/// A number from 0 to 1 that is always the same for the same key.
fn chance(key: u32, more: u32) -> f32 {
    let mut x = key.wrapping_mul(0x9e37_79b9) ^ more.wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 16)).wrapping_mul(0x21f0_aaad);
    x = (x ^ (x >> 15)).wrapping_mul(0x735a_2d97);
    ((x ^ (x >> 15)) >> 8) as f32 / 16_777_216.0
}

fn pick(among: &[&'static str], share: f32) -> &'static str {
    among[((share * among.len() as f32) as usize).min(among.len() - 1)]
}

pub fn build_of(figure: Figure) -> Build {
    match (figure.age, figure.sex) {
        (Age::Child, _) => Build::Child,
        (Age::Youth, _) => Build::Youth,
        (_, Sex::Woman) => Build::Woman,
        (_, Sex::Man) => Build::Man,
    }
}

/// What somebody looks like at work of a trade.
fn craft(trade: Profession, share: f32) -> &'static str {
    match trade {
        Profession::Hand => pick(&["lift", "hammer", "saw", "pick"], share),
        Profession::Farmer => pick(&["hoe", "hoe", "harvest", "plant"], share),
        Profession::Miner => pick(&["mine", "mine", "dig"], share),
        Profession::Scavenger => pick(&["pick", "lift", "chop"], share),
        Profession::Driver => pick(&["fix", "crank"], share),
        Profession::Mechanic => pick(&["hammer", "fix", "saw", "nail"], share),
        Profession::Medic => pick(&["tend", "stand-arms"], share),
        Profession::Nurse => pick(&["talk", "tend", "stand-arms"], share),
        Profession::Scout => "stand",
        Profession::Soldier | Profession::Marksman => "stand",
    }
}

/// One and the same person at one moment.
struct Moment<'a> {
    sim: &'a Sim,
    person: &'a Person,
    now: f32,
    /// Seconds of their own, so that nobody keeps step with somebody else.
    own: f32,
    /// How fast the figure goes, in its own size.
    speed: f32,
}

impl Moment<'_> {
    /// A draw that changes every `long` seconds, at a time of their own.
    fn draw(&self, long: f32, more: u32) -> f32 {
        chance(self.person.id.0, (self.own / long) as u32 * 7 + more)
    }

    fn armed(&self) -> bool {
        self.sim.bears_rifle(self.person)
    }

    /// Seconds since they last shot or struck, while that can be seen.
    fn discharged(&self, pause: f32) -> Option<f32> {
        let since = pause - self.person.reload + (self.now - self.sim.seconds());
        (self.person.reload > 0.0 && since < pause).then_some(since.max(0.0))
    }

    fn walks(&self) -> &'static str {
        let person = self.person;
        if !person.is_grown() {
            return "walk-happy";
        }
        if person.is_wounded() {
            return "limp";
        }
        if matches!(person.task, Task::Flee) {
            return "panic";
        }
        if person.fatigue > 0.85 {
            return "walk-tired";
        }
        ["walk", "walk-casual", "walk-proud"][person.id.0 as usize % 3]
    }

    /// What they do where they stand or go, if they do not lie.
    fn act(&self) -> Act {
        let person = self.person;
        let goes = person.velocity.length_squared() > 0.09 || self.speed > 0.5;
        let own = self.own;
        let mut act = if goes {
            Act::go(self.walks())
        } else {
            self.stands()
        };
        if goes && person.load.is_some_and(|(_, amount)| amount > 0.5) {
            act = act.with("kit-carry", 0.0);
        }
        let target = person.aim.and_then(|aim| self.sim.target_spot(aim));
        if let Some(target) = target
            && person.is_grown()
        {
            let close = target.distance(person.spot()) < BLOW.range + 0.4;
            if !goes {
                act = Act::stay("stand", own);
            }
            if close {
                let strike = if self.armed() { "butt" } else { "swing" };
                let since = self.discharged(BLOW.pause);
                return since.map_or(act.with("rifle-ready", own), |since| {
                    act.with(strike, since)
                });
            }
            let pause = self.sim.weapon(person).pause;
            let since = self.discharged(pause);
            let (aim, fire, reload, long) = if self.armed() {
                ("rifle-aim", "rifle-fire", "rifle-reload", 2.6)
            } else {
                ("pistol-aim", "pistol-fire", "pistol-reload", 1.7)
            };
            act = act.with(aim, own);
            if let Some(since) = since {
                if since < 0.45 {
                    act.fired = Some((fire, since, 1.0 - (since / 0.45).powi(2)));
                } else if pause > 2.0 && since < pause - 0.35 {
                    // Who takes long between two shots is seen loading.
                    let share = (since - 0.45) / (pause - 0.8);
                    act = act.with(reload, share * long);
                    act.fired = None;
                }
            }
        } else if self.armed() && act.upper.is_none() {
            let rests = matches!(act.legs, Legs::Stay(clip, _) if !clip.starts_with("stand"));
            if !rests {
                act = act.with("rifle-ready", own);
            }
        }
        act
    }

    fn stands(&self) -> Act {
        let (person, own, sim) = (self.person, self.own, self.sim);
        let at_work = |clip| Act::stay(clip, own);
        if !person.is_grown() {
            return self.child();
        }
        match person.task {
            Task::Treat { .. } => return at_work("tend"),
            Task::Gather { deposit, done } if done > 0.0 => {
                let good = sim.deposits.iter().find(|d| d.id == deposit);
                let good = good.map_or(Resource::Scrap, |d| d.good);
                return at_work(match good {
                    Resource::Scrap => {
                        pick(&["pick", "chop", "lift", "hammer"], self.draw(11.0, 1))
                    }
                    Resource::Fuel => pick(&["crank", "lift"], self.draw(13.0, 1)),
                    Resource::Water => pick(&["crank", "tend"], self.draw(13.0, 1)),
                    Resource::Food => pick(&["harvest", "pick"], self.draw(10.0, 1)),
                });
            }
            Task::Build { .. } => {
                return at_work(pick(
                    &["hammer", "nail", "saw", "hammer", "lift", "fix"],
                    self.draw(10.0, 2),
                ));
            }
            Task::Learn { .. } => {
                let to = person.training.map_or(person.profession, |t| t.to);
                if to.is_armed() {
                    // They drill: up to the shoulder, down again.
                    let aims = self.draw(4.0, 3) < 0.6;
                    let upper = if aims { "rifle-aim" } else { "rifle-ready" };
                    return at_work("stand").with(upper, own);
                }
                return at_work(craft(to, self.draw(9.0, 3)));
            }
            Task::Work { building, .. } => {
                let kind = sim.buildings[building.index()].kind;
                if kind == BuildingKind::Barracks {
                    let aims = self.draw(5.0, 4) < 0.5;
                    let upper = if aims { "rifle-aim" } else { "rifle-ready" };
                    return at_work("stand").with(upper, own);
                }
                if !kind.is_post() {
                    return at_work(craft(person.profession, self.draw(12.0, 4)));
                }
            }
            Task::Supper => {
                return at_work(if self.draw(9.0, 5) < 0.7 {
                    "eat"
                } else {
                    "drink"
                });
            }
            Task::Rest { .. } => return at_work("sit-ground"),
            _ => {}
        }
        if person.profession == Profession::Scout && self.draw(6.0, 6) < 0.6 {
            // The glasses go up for a while, and down again.
            return Act::stay("stand", own).with("kit-look", own);
        }
        if self.armed() {
            return at_work(pick(
                &["stand", "stand-shift", "stand-hips"],
                self.draw(14.0, 7),
            ));
        }
        let idle = [
            "stand",
            "stand-shift",
            "stand-hips",
            "stand-arms",
            "talk",
            "sit-ground",
        ];
        at_work(pick(&idle, self.draw(16.0, 8)))
    }

    /// Children lend a hand, or play.
    fn child(&self) -> Act {
        let own = self.own;
        match self.person.task {
            Task::Gather { done, .. } if done > 0.0 => return Act::stay("tend", own),
            Task::Build { .. } | Task::Learn { .. } | Task::Work { .. } => {
                return Act::stay(pick(&["tend", "talk", "stand"], self.draw(8.0, 1)), own);
            }
            Task::Rest { .. } | Task::Supper => return Act::stay("sit-ground", own),
            _ => {}
        }
        let play = [
            "stand",
            "jump",
            "dance",
            "throw",
            "sit-ground",
            "tend",
            "cheer",
            "wave",
        ];
        Act::stay(pick(&play, self.draw(5.0, 2)), own)
    }
}

/// The pose of legs that go at `speed` metres a second, `phase` strides in, and the metres of a
/// stride: the two nearest gaits, in step.
fn gait(body: &Body, way: &'static str, speed: f32, phase: f32) -> (Pose, f32) {
    // A walk of their own up to a brisk one; then everybody jogs and runs alike.
    let faster = if way == "panic" { "panic" } else { "run" };
    let slow = body.go(way);
    let mut gaits = [slow, body.go("walk-brisk"), body.go("jog"), body.go(faster)];
    if matches!(way, "limp" | "walk-tired") {
        // They keep it up as long as they can.
        gaits[1] = slow;
    }
    let pace = |i: usize| {
        let own = gaits[i].stride / gaits[i].seconds.max(1e-3);
        if i == 1 && std::ptr::eq(gaits[1], slow) {
            own * 1.7
        } else {
            own
        }
    };
    let above = (1..4).find(|i| speed < pace(*i)).unwrap_or(3);
    let (from, to) = (pace(above - 1), pace(above));
    let share = ((speed - from) / (to - from).max(1e-3)).clamp(0.0, 1.0);
    let (a, b) = (gaits[above - 1], gaits[above]);
    let pose = a
        .phase(phase.rem_euclid(1.0))
        .mix(&b.phase(phase.rem_euclid(1.0)), share);
    (pose, a.stride + (b.stride - a.stride) * share)
}

impl Folk {
    pub fn clear(&mut self, world: &mut World) {
        for (_, actor) in self.actors.drain() {
            world.remove_skin(actor.skin);
        }
        self.now = 0.0;
    }

    /// A new frame at `now` seconds of the match.
    pub fn begin(&mut self, now: f32) {
        self.by = (now - self.now).clamp(0.0, 0.5);
        self.now = now;
        self.frame += 1;
    }

    /// Forgets who was not shown since [`Self::begin`]. Their instances are gone.
    pub fn end(&mut self, world: &mut World) {
        let frame = self.frame;
        self.actors.retain(|_, actor| {
            let stays = actor.seen == frame;
            if !stays {
                world.remove_skin(actor.skin);
            }
            stays
        });
    }

    pub fn show(
        &mut self,
        world: &mut World,
        moves: &Moves,
        sim: &Sim,
        person: &Person,
        placed: &Placed,
    ) -> Shown {
        let (now, by, frame) = (self.now, self.by, self.frame);
        let body = moves.body(build_of(Figure::of(person)));
        let own = now + 40.0 * chance(person.id.0, 11);
        let actor = self.actors.entry(person.id.0).or_insert_with(|| {
            let pose = body.go("stand").at(own);
            Actor {
                skin: world.add_skin(&body.palette(&pose)),
                pose,
                from: pose,
                clips: ("", ""),
                began: now - 10.0,
                phase: chance(person.id.0, 12),
                at: placed.feet,
                speed: 0.0,
                yaw: placed.facing,
                twist: 0.0,
                health: person.health,
                hurt: -10.0,
                fell: None,
                rose: -10.0,
                lies: 0.0,
                seen: frame,
            }
        });
        actor.seen = frame;
        let act = actor.think(sim, body, person, placed, (now, own, by));
        actor.play(body, person, &act, (now, own, by));
        actor.turn(sim, person, placed, by);

        let mut pose = actor.pose;
        pose.turns[CHEST] = Quat::from_rotation_y(-actor.twist) * pose.turns[CHEST];
        let (wanted, kick) = placed.recoil;
        if kick > 0.0 && wanted > 0.0 {
            // The shot pushes the shoulder back; the feet stay.
            pose.turns[CHEST] = Quat::from_rotation_z(kick * 2.4) * pose.turns[CHEST];
        }
        let palette = body.palette(&pose);
        world.set_skin(actor.skin, &palette);
        let place = placed.seat.map_or_else(
            || {
                let up = Vec3::Y
                    .lerp(placed.ground, actor.lies)
                    .normalize_or(Vec3::Y);
                Mat4::from_scale_rotation_translation(
                    Vec3::splat(placed.size),
                    Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(-actor.yaw),
                    placed.feet,
                )
            },
            |(seat, _)| seat * Mat4::from_translation(Vec3::NEG_Y * SEAT),
        );
        Shown {
            skin: actor.skin,
            place,
            fist: body.joint(&palette, HELD.1),
            palette,
            pistol: act
                .upper
                .is_some_and(|(clip, _)| clip.starts_with("pistol")),
        }
    }
}

impl Actor {
    /// What somebody does now, and what became of them since the last frame.
    fn think(
        &mut self,
        sim: &Sim,
        body: &Body,
        person: &Person,
        placed: &Placed,
        (now, own, by): (f32, f32, f32),
    ) -> Act {
        let moved = Vec2::new(placed.feet.x - self.at.x, placed.feet.z - self.at.z).length();
        self.at = placed.feet;
        let moved = if moved > 3.0 || placed.seat.is_some() {
            0.0
        } else {
            moved / placed.size
        };
        if by > 0.0 {
            let quick = 1.0 - (-14.0 * by).exp();
            self.speed += (moved / by - self.speed) * quick;
        }
        if person.health < self.health - 0.5 && person.is_up() {
            self.hurt = now;
        }
        self.health = person.health;
        let lies = person.down.is_some() || person.fate != Fate::Here;
        if lies {
            let fresh = if self.clips.0.is_empty() { 10.0 } else { 0.0 };
            self.fell.get_or_insert(now - placed.dead.unwrap_or(fresh));
        } else if self.fell.take().is_some() {
            self.rose = now;
        }
        self.lies += (f32::from(u8::from(lies)) - self.lies) * (1.0 - (-6.0 * by).exp());

        let act = if let Some((_, drives)) = placed.seat {
            Act::stay(if drives { "drive" } else { "ride" }, own)
        } else if let Some(fell) = self.fell {
            let since = now - fell;
            if person.is_grown() {
                if placed.dead.is_some() && !self.clips.0.starts_with("lie") {
                    let deaths = ["die-a", "die-b", "die-c", "die-d"];
                    let how = if deaths.contains(&self.clips.0) {
                        self.clips.0
                    } else {
                        pick(&deaths, chance(person.id.0, 13))
                    };
                    Act::stay(how, since)
                } else if placed.dead.is_some() {
                    Act::stay("lie", 0.0)
                } else if since < body.go("knocked-down").seconds {
                    Act::stay("knocked-down", since)
                } else {
                    Act::stay("lie", own)
                }
            } else {
                // A child is never shown hurt, only lying down.
                Act::stay("kit-sleep", own)
            }
        } else if now - self.rose < body.go("get-up").seconds
            && person.is_grown()
            && self.speed < 0.5
        {
            Act::stay("get-up", now - self.rose)
        } else {
            let moment = Moment {
                sim,
                person,
                now,
                own,
                speed: self.speed,
            };
            moment.act()
        };
        if let Legs::Go(way) = act.legs {
            let (_, stride) = gait(body, way, self.speed, 0.0);
            self.phase += moved / stride.max(0.3);
        }
        act
    }

    /// Brings the pose to where `act` has it now.
    fn play(&mut self, body: &Body, person: &Person, act: &Act, (now, own, _): (f32, f32, f32)) {
        if act.clips() != self.clips {
            self.from = self.pose;
            // The first act is not passed into.
            self.began = if self.clips.0.is_empty() {
                now - 10.0
            } else {
                now
            };
            self.clips = act.clips();
        }
        let mut pose = match act.legs {
            Legs::Go(way) => {
                let (goes, _) = gait(body, way, self.speed, self.phase);
                // Between standing and a first step.
                let share = ((self.speed - STILL) / 0.55).clamp(0.0, 1.0);
                body.go("stand").at(own).mix(&goes, share)
            }
            Legs::Stay(name, at) => {
                let clip = body.go(name);
                let once = name.starts_with("die") || matches!(name, "knocked-down" | "get-up");
                if clip.loops || once {
                    clip.at(at)
                } else {
                    // Work that is done over and over, from its beginning.
                    clip.at((now - self.began) % clip.seconds)
                }
            }
        };
        if let Some((name, at)) = act.upper {
            pose = pose.with_upper(&body.go(name).at(at), 1.0);
        }
        if let Some((name, at, share)) = act.fired {
            pose = pose.with_upper(&body.go(name).at(at), share);
        }
        let hurt = now - self.hurt;
        let flinch = body.go(if chance(person.id.0, self.hurt.to_bits()) < 0.7 {
            "flinch-front"
        } else {
            "flinch-back"
        });
        if hurt < flinch.seconds && person.is_grown() {
            let share = (hurt / flinch.seconds * std::f32::consts::PI).sin();
            pose = pose.with_upper(&flinch.at(hurt), share);
        }
        let falls = self.clips.0.starts_with("die") || self.clips.0 == "knocked-down";
        let share = (now - self.began) / if falls { 0.12 } else { BLEND };
        let share = share.clamp(0.0, 1.0);
        self.pose = self.from.mix(&pose, share * share * (3.0 - 2.0 * share));
    }

    /// Turns the feet to where they go and the chest to whom they aim at.
    fn turn(&mut self, sim: &Sim, person: &Person, placed: &Placed, by: f32) {
        if self.fell.is_some() {
            return;
        }
        let quick = 1.0 - (-TURNS * by).exp();
        let target = person.aim.and_then(|aim| sim.target_spot(aim));
        let target = target.map(|at| bearing(at - person.spot()));
        let goes = person.velocity.length_squared() > 0.09;
        let ahead = if goes {
            bearing(person.velocity)
        } else {
            target.unwrap_or(placed.facing)
        };
        self.yaw += half_turn(ahead - self.yaw) * quick;
        let twist = target.map_or(0.0, |target| {
            let off = half_turn(target - self.yaw);
            // Nobody looks at what is behind them while they run.
            if off.abs() > 2.4 { 0.0 } else { off }
        });
        self.twist += (twist.clamp(-TWIST, TWIST) - self.twist) * quick;
    }
}

/// Seconds of the match at a share of the tick being shown.
pub fn clock(sim: &Sim, share: f32) -> f32 {
    sim.seconds() + share * TICK
}
