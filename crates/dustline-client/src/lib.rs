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
#[cfg(not(target_arch = "wasm32"))]
mod offscreen;
mod settings;
mod shape;
mod stage;
mod texture;
mod ui;
#[cfg(target_arch = "wasm32")]
mod web;
mod words;

use winit::event_loop::EventLoop;

/// How a match is started.
#[derive(Clone, Copy, Debug, Default)]
pub struct Start {
    /// The land and everybody's fate; a new one each time without it.
    pub seed: Option<u64>,
    /// A scripted leader plays the player's tribe, to watch or to check.
    pub autoplay: bool,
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
    let start = Start {
        seed: web::query("seed").and_then(|seed| seed.parse().ok()),
        autoplay: web::query("autoplay").is_some(),
    };
    let event_loop = EventLoop::<app::GpuReady>::with_user_event()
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
