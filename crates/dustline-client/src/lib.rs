//! Dustline's client: one crate for the native window and the browser page. [`game`] plays a
//! [`dustline_sim::World`] and shows it; [`app`] gives it a window, [`run`] also an offscreen
//! frame for captures.

mod app;
mod audio;
mod camera;
mod controls;
mod effects;
mod game;
mod gpu;
mod hud;
mod kit;
mod menu;
#[cfg(not(target_arch = "wasm32"))]
mod offscreen;
mod settings;
mod shape;
mod stage;
mod store;
mod texture;
mod ui;
#[cfg(target_arch = "wasm32")]
mod web;
mod words;

use dustline_sim::land::LandSize;
use dustline_sim::{Clan, Difficulty, FogOfWar, Rival, Setup};
use winit::event_loop::EventLoop;

/// How a match is started.
#[derive(Clone, Debug, Default)]
pub struct Start {
    /// The match to begin with; without one the player sets it up.
    pub setup: Option<Setup>,
    /// A scripted leader plays the player's tribe, to watch or to check.
    pub autoplay: bool,
}

impl Start {
    /// From what the command line or the page's address says: `seed` a number, `land` a size,
    /// `clan` whom the player leads, `rivals` the enemies with commas between them, each a skill, a
    /// clan or both (`hard-kestrels`), and `fog` how much is hidden. One of them is enough.
    fn read(option: impl Fn(&str) -> Option<String>, autoplay: bool) -> Result<Self, String> {
        let (seed, land, rivals) = (option("seed"), option("land"), option("rivals"));
        let (fog, clan) = (option("fog"), option("clan"));
        let chosen = [&seed, &land, &rivals, &fog, &clan];
        if !autoplay && chosen.iter().all(|option| option.is_none()) {
            return Ok(Self::default());
        }
        let mut setup = Setup::duel(new_seed());
        if let Some(seed) = seed {
            setup.seed = seed.parse().map_err(|_| format!("no seed: {seed}"))?;
        }
        if let Some(name) = land {
            let mut all = LandSize::ALL.into_iter();
            let known = all.find(|size| size.name().eq_ignore_ascii_case(&name));
            setup.land = known.ok_or_else(|| format!("no size of land: {name}"))?;
        }
        if let Some(name) = fog {
            setup.fog = match name.as_str() {
                "off" => FogOfWar::Off,
                "mapped" => FogOfWar::Mapped,
                "unknown" => FogOfWar::Unknown,
                _ => return Err(format!("no fog: {name}")),
            };
        }
        if let Some(names) = rivals {
            setup.rivals = names.split(',').map(rival).collect::<Result<_, _>>()?;
        }
        if let Some(name) = clan {
            setup.clan = find_clan(&name).ok_or_else(|| format!("no tribe: {name}"))?;
        }
        Ok(Self {
            setup: Some(setup.fitted()),
            autoplay,
        })
    }
}

fn find_clan(name: &str) -> Option<Clan> {
    let mut all = Clan::ALL.into_iter();
    all.find(|clan| clan.name().eq_ignore_ascii_case(name))
}

/// An enemy from `hard`, `kestrels` or `hard-kestrels`.
fn rival(text: &str) -> Result<Rival, String> {
    let mut rival = Rival::from(Difficulty::Normal);
    for name in text.split('-') {
        let mut all = Difficulty::ALL.into_iter();
        if let Some(skill) = all.find(|skill| skill.name().eq_ignore_ascii_case(name)) {
            rival.skill = skill;
        } else {
            let clan = find_clan(name).ok_or_else(|| format!("no such enemy: {name}"))?;
            rival.clan = Some(clan);
        }
    }
    Ok(rival)
}

/// Opens the window (or the page's canvas) and plays until it closes; with `--frames` it plays
/// offscreen instead.
///
/// # Panics
///
/// If the platform has no event loop.
pub fn run() {
    #[cfg(not(target_arch = "wasm32"))]
    let start = match offscreen::Args::parse(std::env::args().skip(1)) {
        Ok(args) if args.frames.is_some() => {
            if let Err(error) = offscreen::run(&args) {
                fail(&error);
                std::process::exit(1);
            }
            return;
        }
        Ok(args) => args.start,
        Err(error) => {
            fail(&error);
            std::process::exit(2);
        }
    };
    #[cfg(target_arch = "wasm32")]
    let start = Start::read(web::query, web::query("autoplay").is_some()).unwrap_or_else(|why| {
        log(&why);
        Start::default()
    });
    let event_loop = EventLoop::<app::Ready>::with_user_event()
        .build()
        .expect("an event loop");
    #[allow(unused_mut)]
    let mut app = app::App::new(event_loop.create_proxy(), start);
    #[cfg(not(target_arch = "wasm32"))]
    if let Err(error) = event_loop.run_app(&mut app) {
        fail(&error.to_string());
    }
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(app);
    }
}

/// A seed nobody has seen yet.
fn new_seed() -> u64 {
    let since = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH);
    // Short enough to read out to somebody.
    since.map_or(1, |time| time.as_millis() as u64 % 1_000_000)
}

fn log(message: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("{message}");
    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&message.into());
}

/// A fatal error: logged, and shown on the page in the browser.
fn fail(message: &str) {
    log(message);
    #[cfg(target_arch = "wasm32")]
    web::show_error(message);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_can_name_a_whole_skirmish() {
        let read = |options: &[(&str, &str)]| {
            let options: Vec<(String, String)> = options
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect();
            let option = |name: &str| {
                let found = options.iter().find(|(known, _)| known == name);
                found.map(|(_, value)| value.clone())
            };
            Start::read(option, false).map(|start| start.setup)
        };
        assert_eq!(read(&[]), Ok(None), "the player sets it up");
        assert_eq!(read(&[("seed", "5")]), Ok(Some(Setup::duel(5))));
        let whole = [
            ("seed", "7"),
            ("land", "large"),
            ("rivals", "hard-kestrels,easy,thornwell"),
            ("clan", "saltwalkers"),
        ];
        let setup = read(&whole).unwrap().unwrap();
        assert_eq!((setup.seed, setup.land), (7, LandSize::Large));
        assert_eq!(setup.clan, Clan::Saltwalkers);
        let [first, second, third] = setup.rivals[..] else {
            panic!("{:?}", setup.rivals);
        };
        assert_eq!(first.clan, Some(Clan::Kestrels));
        assert_eq!(
            (first.skill, second.skill),
            (Difficulty::Hard, Difficulty::Easy)
        );
        assert_eq!((second.clan, third.clan), (None, Some(Clan::Thornwell)));
        assert!(read(&[("land", "flat")]).is_err());
    }
}
