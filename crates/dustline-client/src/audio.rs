//! The match's sounds through game-audio's director: kira natively, Web Audio in the browser.
//! The clips are generated tones and noise.

use dustline_sim::{Event, Target, TribeId, World};
use game_audio::{AudioSettings, CueEvent, Director, DirectorConfig, SoundManifest};
use render_engine::glam::Vec3;

const MANIFEST: &str = r#"{
  "attenuation": { "min_distance": 35, "max_distance": 230 },
  "clips": [
    { "id": "rifle", "source": { "tone": { "frequency_hz": 1300, "duration_ms": 70, "waveform": "noise", "amplitude": 0.5 } } },
    { "id": "gun", "source": { "tone": { "frequency_hz": 520, "duration_ms": 80, "waveform": "noise", "amplitude": 0.6 } } },
    { "id": "thud", "source": { "tone": { "frequency_hz": 90, "duration_ms": 160, "waveform": "noise", "amplitude": 0.6 } } },
    { "id": "boom", "source": { "tone": { "frequency_hz": 44, "duration_ms": 720, "waveform": "noise", "amplitude": 0.95 } } },
    { "id": "click", "source": { "tone": { "frequency_hz": 420, "duration_ms": 22, "waveform": "square", "amplitude": 0.16 } } },
    { "id": "refuse", "source": { "tone": { "frequency_hz": 150, "duration_ms": 120, "waveform": "saw", "amplitude": 0.2 } } },
    { "id": "order", "source": { "tone": { "frequency_hz": 620, "duration_ms": 50, "waveform": "triangle", "amplitude": 0.3 } } },
    { "id": "hammer", "source": { "tone": { "frequency_hz": 700, "duration_ms": 45, "waveform": "noise", "amplitude": 0.4 } } },
    { "id": "good", "source": { "tone": { "frequency_hz": 523, "duration_ms": 180, "waveform": "triangle", "amplitude": 0.3 } } },
    { "id": "alarm", "source": { "tone": { "frequency_hz": 311, "duration_ms": 420, "waveform": "square", "amplitude": 0.18 } } },
    { "id": "horn", "source": { "tone": { "frequency_hz": 294, "duration_ms": 1100, "waveform": "saw", "amplitude": 0.3 } } },
    { "id": "drum", "source": { "tone": { "frequency_hz": 73, "duration_ms": 900, "waveform": "sine", "amplitude": 0.7 } } }
  ],
  "cues": [
    { "kind": "shot.rifle", "clips": ["rifle"], "max_voices": 6, "gain_db": -9, "cooldown_ms": 35, "pitch_jitter": 0.18, "spatial": true },
    { "kind": "shot.gun", "clips": ["gun"], "max_voices": 4, "gain_db": -8, "cooldown_ms": 45, "pitch_jitter": 0.1, "spatial": true },
    { "kind": "person.fell", "clips": ["thud"], "max_voices": 3, "gain_db": -5, "cooldown_ms": 90, "pitch_jitter": 0.2, "spatial": true },
    { "kind": "destroyed", "clips": ["boom"], "priority": 70, "max_voices": 2, "cooldown_ms": 180, "pitch_jitter": 0.08, "spatial": true },
    { "kind": "building.placed", "clips": ["hammer"], "max_voices": 2, "gain_db": -6, "pitch_jitter": 0.2, "spatial": true },
    { "kind": "news.good", "clips": ["good"], "max_voices": 1, "gain_db": -11, "cooldown_ms": 900 },
    { "kind": "news.alarm", "clips": ["alarm"], "priority": 80, "max_voices": 1, "gain_db": -6, "cooldown_ms": 4000 },
    { "kind": "ui.click", "clips": ["click"], "max_voices": 2, "gain_db": -9, "cooldown_ms": 40 },
    { "kind": "ui.order", "clips": ["order"], "max_voices": 2, "gain_db": -9, "cooldown_ms": 60 },
    { "kind": "ui.refused", "clips": ["refuse"], "max_voices": 1, "gain_db": -6, "cooldown_ms": 150 },
    { "kind": "match.won", "clips": ["horn"], "priority": 90, "max_voices": 1, "gain_db": -6 },
    { "kind": "match.lost", "clips": ["drum"], "priority": 90, "max_voices": 1, "gain_db": -4 }
  ]
}"#;

#[cfg(not(target_arch = "wasm32"))]
type Output = Option<game_audio::KiraBackend>;
#[cfg(target_arch = "wasm32")]
type Output = game_audio::WebAudioBackend;

pub struct Sounds {
    director: Director,
    output: Output,
    cues: u64,
}

impl Sounds {
    pub fn new() -> Self {
        let manifest = SoundManifest::from_json(MANIFEST).expect("the sound manifest parses");
        #[cfg(not(target_arch = "wasm32"))]
        let output = game_audio::KiraBackend::new()
            .inspect_err(|error| eprintln!("audio unavailable: {error}"))
            .ok();
        #[cfg(target_arch = "wasm32")]
        let output = game_audio::WebAudioBackend::new("");
        Self {
            director: Director::new(manifest, DirectorConfig::default()),
            output,
            cues: 0,
        }
    }

    pub fn set_volume(&mut self, master: f32) {
        self.director.apply_settings(AudioSettings {
            master,
            ..AudioSettings::default()
        });
    }

    /// Call from a user gesture: the browser starts audio only after one.
    pub fn unlock(&mut self) {
        #[cfg(target_arch = "wasm32")]
        self.output.unlock();
    }

    pub fn cue(&mut self, kind: &str, at: Option<Vec3>, now_ms: f64) {
        self.cues += 1;
        let mut event = CueEvent::new(format!("{kind}:{}", self.cues), kind);
        if let Some(at) = at {
            event = event.at(at.to_array());
        }
        self.director.trigger(&event, now_ms);
    }

    pub fn tick(&mut self, world: &World, events: &[Event], us: TribeId, now_ms: f64) {
        for event in events {
            match *event {
                Event::Shot { from, heavy, .. } => {
                    let kind = if heavy { "shot.gun" } else { "shot.rifle" };
                    self.cue(kind, Some(from), now_ms);
                }
                Event::Down(id) => {
                    let at = world.people[id.index()].at;
                    self.cue("person.fell", Some(at), now_ms);
                }
                Event::Destroyed(target) => {
                    let at = match target {
                        Target::Person(id) => world.people[id.index()].at,
                        Target::Vehicle(id) => world.vehicles[id.index()].at,
                        Target::Building(id) => {
                            world.land.above(world.buildings[id.index()].at, 1.0)
                        }
                    };
                    self.cue("destroyed", Some(at), now_ms);
                }
                Event::Placed(id) => {
                    let at = world.land.above(world.buildings[id.index()].at, 1.0);
                    self.cue("building.placed", Some(at), now_ms);
                }
                Event::Finished(id) if world.buildings[id.index()].tribe == us => {
                    self.cue("news.good", None, now_ms);
                }
                Event::Made(id) if world.vehicles[id.index()].tribe == us => {
                    self.cue("news.good", None, now_ms);
                }
                Event::Trained(id) | Event::Joined(id) if world.people[id.index()].tribe == us => {
                    self.cue("news.good", None, now_ms);
                }
                Event::Founded(id) if world.bases[id.index()].tribe == us => {
                    self.cue("news.good", None, now_ms);
                }
                Event::Defeated { tribe, .. } => {
                    let kind = if tribe == us {
                        "match.lost"
                    } else if world.winner == Some(us) {
                        "match.won"
                    } else {
                        "news.good"
                    };
                    self.cue(kind, None, now_ms);
                }
                _ => {}
            }
        }
    }

    /// Plays what is due, heard from the camera.
    pub fn pump(&mut self, eye: Vec3, right: Vec3) {
        self.director.set_listener(eye.to_array(), right.to_array());
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(output) = &mut self.output {
            self.director.pump(output);
        } else {
            self.director.drain();
        }
        #[cfg(target_arch = "wasm32")]
        self.director.pump(&mut self.output);
    }
}
