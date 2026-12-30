//! Plays without a window and writes pictures as PNG files, to look at what a change does:
//! `cargo run --release -p dustline-client -- --frames 6000 --seed 5 --autoplay --screenshot base.png`.

use crate::Start;
use crate::game::{Game, US};
use crate::gpu::Gpu;
use dustline_sim::{BuildingKind, Setup, TICK, World};
use render_engine::glam::Vec2;
use std::path::{Path, PathBuf};

/// The command line.
#[derive(Default)]
pub struct Args {
    /// Play so many ticks offscreen instead of opening a window.
    pub frames: Option<u32>,
    pub start: Start,
    /// Where the last frame goes, and with `--every N` every N-th one, numbered.
    screenshot: Option<PathBuf>,
    every: Option<u32>,
    /// The first tick there is a picture of with `--every`.
    from: u32,
    /// Go on for so many ticks once what was waited for has come, with pictures of them alone.
    linger: Option<u32>,
    /// Stop earlier, when shots are fired.
    until_fight: bool,
    /// Or only when two enemy tribes fire at each other.
    until_clash: bool,
    /// Until what only the player's people have is in use.
    until_own: bool,
    /// A picture without the panels.
    bare: bool,
    look: Option<String>,
    distance: Option<f32>,
    /// Degrees the camera is turned, and how steeply it looks down.
    turn: f32,
    pitch: Option<f32>,
    /// Panels to open: `menu`, `people`, `help`, `soldier`, `soldiers`, `truck`, `workshop`, `camp`,
    /// `own`, `neighbour`.
    open: Vec<String>,
    size: Option<(u32, u32)>,
}

const USAGE: &str = "usage: dustline-client [--seed N] [--land small|medium|large] \
    [--clan TRIBE] [--rivals easy|normal|hard[-TRIBE],...] [--fog unknown|mapped|off] [--autoplay] \
    [--frames TICKS [--until-fight|--until-clash|--until-own] [--screenshot FILE [--every N [--from TICK] [--linger TICKS]]] \
    [--look peoples|own|base|middle|site|fight|clash|enemy|scout|person:N|X,Y] [--bare] \
    [--distance M] [--turn DEGREES] [--pitch DEGREES] \
    [--open menu|people|choose|help|soldier|soldiers|scout|mother|child|truck|workshop|camp|own|neighbour]... [--size WxH]]";

impl Args {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut parsed = Self::default();
        let mut setup: Vec<(String, String)> = Vec::new();
        let mut autoplay = false;
        while let Some(name) = args.next() {
            match name.as_str() {
                "--autoplay" => {
                    autoplay = true;
                    continue;
                }
                "--bare" => {
                    parsed.bare = true;
                    continue;
                }
                "--until-fight" => {
                    parsed.until_fight = true;
                    continue;
                }
                "--until-own" => {
                    parsed.until_own = true;
                    continue;
                }
                "--until-clash" => {
                    parsed.until_clash = true;
                    continue;
                }
                _ => {}
            }
            let value = args.next().ok_or(USAGE)?;
            let real = || value.parse::<f32>().map_err(|_| USAGE.to_owned());
            let number = || value.parse::<u32>().map_err(|_| USAGE.to_owned());
            match name.as_str() {
                "--frames" => parsed.frames = Some(number()?),
                "--seed" | "--land" | "--rivals" | "--fog" | "--clan" => {
                    setup.push((name[2..].to_owned(), value))
                }
                "--every" => parsed.every = Some(number()?.max(1)),
                "--from" => parsed.from = number()?,
                "--linger" => parsed.linger = Some(number()?),
                "--screenshot" => parsed.screenshot = Some(value.into()),
                "--look" => parsed.look = Some(value),
                "--distance" => parsed.distance = Some(real()?),
                "--turn" => parsed.turn = real()?.to_radians(),
                "--pitch" => parsed.pitch = Some(real()?.to_radians()),
                "--open" => parsed.open.push(value),
                "--size" => {
                    let (width, height) = value.split_once('x').ok_or(USAGE)?;
                    let side = |side: &str| side.parse::<u32>().map_err(|_| USAGE.to_owned());
                    parsed.size = Some((side(width)?.max(1), side(height)?.max(1)));
                }
                _ => return Err(USAGE.to_owned()),
            }
        }
        let option = |name: &str| {
            let found = setup.iter().find(|(known, _)| known == name);
            found.map(|(_, value)| value.clone())
        };
        parsed.start = Start::read(option, autoplay).map_err(|why| format!("{why}\n{USAGE}"))?;
        Ok(parsed)
    }
}

fn place(world: &World, look: &str) -> Option<Vec2> {
    match look {
        "base" => world.bases_of(US).next().map(|b| b.at),
        "middle" => Some(Vec2::ZERO),
        "site" => world.land.places.contested.first().map(|(at, _)| *at),
        one if one.starts_with("person:") => {
            let id: usize = one[7..].parse().ok()?;
            world.people.get(id).map(|p| p.spot())
        }
        "scout" => world.folk(US).find(|p| p.is_scout()).map(|p| p.spot()),
        "own" => {
            // Where it is used, if it is anywhere.
            let vehicles = world.vehicles_of(US).filter(|v| v.kind.owner().is_some());
            let vehicle = vehicles.max_by_key(|v| (v.aim.is_some(), v.riders.len()));
            let mut buildings = world.buildings.iter();
            let building = buildings.find(|b| b.tribe == US && !b.gone && b.kind.owner().is_some());
            vehicle.map(|v| v.spot()).or_else(|| building.map(|b| b.at))
        }
        "enemy" => world.bases.iter().find(|b| b.tribe != US).map(|b| b.at),
        "fight" | "clash" => {
            let ours_too = look == "fight";
            let mut people = world.people.iter();
            people
                .find(|p| {
                    let foe = p.aim.and_then(|aim| world.target_tribe(aim));
                    p.is_soldier() && foe.is_some_and(|foe| ours_too || p.tribe != US && foe != US)
                })
                .map(|p| p.spot())
        }
        at => {
            let (x, y) = at.split_once(',')?;
            Some(Vec2::new(x.parse().ok()?, y.parse().ok()?))
        }
    }
}

/// Whether children learn, somebody shoots from it, or whatever else it is for.
fn is_own_in_use(world: &World) -> bool {
    let shoots = |id| {
        let mut staff = world.staff(id);
        staff.any(|p| p.aim.is_some() && world.post_of(p).is_some())
    };
    let mut buildings = world.buildings.iter();
    let building = buildings.any(|b| {
        b.tribe == US
            && b.is_ready()
            && match b.kind {
                BuildingKind::LanternHouse => {
                    let young = world.residents(b.base).filter(|p| !p.is_grown());
                    young.filter(|p| p.training.is_some()).count() > 1
                }
                BuildingKind::Eyrie => shoots(b.id),
                BuildingKind::DeepWell => true,
                _ => false,
            }
    });
    let mut vehicles = world.vehicles_of(US);
    building || vehicles.any(|v| v.kind.owner().is_some() && v.aim.is_some())
}

pub fn run(args: &Args) -> Result<(), String> {
    let (width, height) = args.size.unwrap_or((1280, 720));
    let mut gpu = Gpu::offscreen(width, height)?;
    let mut start = args.start.clone();
    start.setup.get_or_insert_with(|| Setup::duel(1));
    let mut game = Game::new(&mut gpu, None, start);
    let kits = crate::kit::read(gpu.encoding())?;
    game.stock(&mut gpu, kits)?;
    gpu.warm_up();
    let frames = args.frames.unwrap_or(1).max(1);
    let mut turned = false;
    // The tick after which nothing more is played, once what was waited for has come.
    let mut end = None;
    let mut fought = None;
    for frame in 1..=frames {
        // A hair over a tick, so that every frame plays exactly one. Only pictures are drawn:
        // a software GPU takes seconds for a frame.
        let seconds = TICK * 1.000_01;
        game.play(&mut gpu, seconds);
        if end.is_none()
            && (args.until_fight && game.is_fight_on()
                || args.until_clash && game.is_clash_on()
                || args.until_own && frame % 10 == 0 && is_own_in_use(game.world()))
        {
            end = Some(frame + args.linger.unwrap_or(0));
        }
        let last = frame == frames || end == Some(frame);
        let shows = frame >= args.from && (args.linger.is_none() || end.is_some());
        let turn_of = args.every.is_some_and(|every| frame % every == 0);
        if !last && !(shows && turn_of) {
            continue;
        }
        if let Some(look) = &args.look {
            let at = if look == "peoples" {
                Some(game.parade())
            } else if matches!(look.as_str(), "fight" | "clash") {
                // The picture stays where the fight began.
                fought = fought.or_else(|| place(game.world(), look));
                fought
            } else {
                place(game.world(), look)
            };
            let at = at.unwrap_or(Vec2::ZERO);
            let turn = if turned { 0.0 } else { args.turn };
            turned = true;
            let pitch = args.pitch.unwrap_or(0.92);
            game.pose(at, args.distance.unwrap_or(60.0), turn, pitch);
        }
        if args.bare {
            game.lay_bare();
        }
        for panel in &args.open {
            game.open(panel);
        }
        game.draw(&mut gpu)?;

        if let Some(path) = &args.screenshot {
            if last {
                write(&gpu, path)?;
            } else {
                let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                write(&gpu, &path.with_file_name(format!("{stem}-{frame:05}.png")))?;
            }
        }
        if last {
            break;
        }
    }
    println!("{}", game.state(gpu.renderer()));
    Ok(())
}

fn write(gpu: &Gpu, path: &Path) -> Result<(), String> {
    let (width, height, pixels) = gpu.read_frame()?;
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&pixels))
        .map_err(|error| format!("{}: {error}", path.display()))
}
