//! The screen before a match: the land, the enemies, the seed, and the match that was left.

use super::{BAD, Button, FADED, GOLD, Hud, INK, RAISED, Shown, Side};
use crate::menu::{Left, Menu};
use crate::stage::banner;
use dustline_sim::land::LandSize;
use dustline_sim::{Difficulty, FogOfWar, TribeId};
use render_engine::glam::{Vec2, Vec4};

/// The panel in layout pixels; the land's picture takes its right half.
const PANEL: Vec2 = Vec2::new(900.0, 612.0);
const PICTURE: f32 = 380.0;

const fn meaning(skill: Difficulty) -> &'static str {
    match skill {
        Difficulty::Easy => "Slow to decide, with few soldiers, and rarely raids.",
        Difficulty::Normal => "Raids where few defend and attacks when it is stronger.",
        Difficulty::Hard => "Arms early, holds the sites it uses and strikes once it is stronger.",
    }
}

impl Hud {
    pub(super) fn setup(&mut self, shown: &Shown, menu: &Menu, size: Vec2) {
        // The panel is all there is and has to fit, whatever the window's shape.
        self.scale = self
            .scale
            .max((size.x / 1100.0).min(size.y / 640.0).min(1.6))
            .min(size.x / (PANEL.x + 16.0))
            .min(size.y / (PANEL.y + 16.0));
        let s = self.scale;
        self.click(Vec2::ZERO, size, Button::Panel);
        let panel = PANEL * s;
        let at = ((size - panel) / 2.0).round();
        self.panel(at, panel);
        self.rect(at, panel, 6.0, Vec4::new(0.012, 0.012, 0.013, 0.62));
        let put = |x: f32, y: f32| at + Vec2::new(x, y) * s;
        self.text("DUSTLINE", put(28.0, 36.0), 32.0, GOLD, Side::Left);
        let line = "The wasteland cannot feed them all. Be the last tribe standing.";
        self.text(line, put(28.0, 66.0), 15.0, INK, Side::Left);
        self.left(menu, at);

        self.text("LAND", put(28.0, 164.0), 13.0, FADED, Side::Left);
        for (i, land) in LandSize::ALL.into_iter().enumerate() {
            let place = put(28.0 + 144.0 * i as f32, 176.0);
            let key = Vec2::new(136.0, 32.0) * s;
            let on = menu.setup.land == land;
            self.push(land.name(), place, key, on, true, Button::Land(land));
            let most = land.tribes();
            let tip = format!("{:.0} m wide, for up to {most} tribes", land.metres());
            self.hint(place, key, &[&tip]);
        }

        self.text("TRIBES", put(28.0, 230.0), 13.0, FADED, Side::Left);
        self.dot(put(35.0, 254.0), 12.0, banner(shown.us));
        self.text(shown.us.name(), put(50.0, 254.0), 16.0, INK, Side::Left);
        self.text("yours", put(166.0, 254.0), 14.0, FADED, Side::Left);
        for (i, skill) in menu.setup.rivals.iter().enumerate() {
            let tribe = TribeId(i as u32 + 1);
            let y = 286.0 + 34.0 * i as f32;
            self.dot(put(35.0, y), 12.0, banner(tribe));
            self.text(tribe.name(), put(50.0, y), 16.0, INK, Side::Left);
            for (j, level) in Difficulty::ALL.into_iter().enumerate() {
                let place = put(166.0 + 98.0 * j as f32, y - 14.0);
                let key = Vec2::new(94.0, 28.0) * s;
                let button = Button::Skill(i as u8, level);
                self.push(level.name(), place, key, *skill == level, true, button);
                self.hint(
                    place,
                    key,
                    &[
                        meaning(level),
                        "Every tribe lives by the same rules and gets nothing for free.",
                    ],
                );
            }
        }
        let y = 272.0 + 34.0 * menu.setup.rivals.len() as f32;
        let key = Vec2::new(150.0, 28.0) * s;
        let mut x = 28.0;
        if menu.has_room() {
            self.push(
                "Another enemy",
                put(x, y),
                key,
                false,
                true,
                Button::MoreRivals,
            );
            x += 158.0;
        }
        if menu.setup.rivals.len() > 1 {
            self.push(
                "One fewer",
                put(x, y),
                key,
                false,
                true,
                Button::FewerRivals,
            );
        }

        self.text("SIGHT", put(28.0, 462.0), 13.0, FADED, Side::Left);
        for (i, fog) in FogOfWar::ALL.into_iter().enumerate() {
            let place = put(28.0 + 144.0 * i as f32, 474.0);
            let key = Vec2::new(136.0, 30.0) * s;
            let on = menu.setup.fog == fog;
            self.push(fog.name(), place, key, on, true, Button::Fog(fog));
            let tip = match fog {
                FogOfWar::Unknown => "Everybody has to find the sites and the others first.",
                FogOfWar::Mapped => "The sites are known, but not who is where.",
                FogOfWar::Off => "Everybody sees everything, always.",
            };
            self.hint(place, key, &[tip, "It is the same for every tribe."]);
        }

        for (i, level) in Difficulty::ALL.into_iter().enumerate() {
            let y = PANEL.y - 82.0 + 20.0 * i as f32;
            self.text(level.name(), put(28.0, y), 13.0, FADED, Side::Left);
            self.text(meaning(level), put(78.0, y), 13.0, FADED, Side::Left);
        }

        // The land as it will be.
        let picture = put(PANEL.x - PICTURE - 28.0, 28.0);
        self.rect(
            picture - Vec2::splat(3.0 * s),
            Vec2::splat((PICTURE + 6.0) * s),
            2.0,
            RAISED,
        );
        self.chart(shown, picture, (PICTURE * s).round(), 64);
        let x = PANEL.x - PICTURE - 28.0;
        let y = 28.0 + PICTURE + 30.0;
        self.text("LAND NUMBER", put(x, y), 13.0, FADED, Side::Left);
        let seed = menu.setup.seed.to_string();
        self.text(&seed, put(x + 98.0, y), 20.0, INK, Side::Left);
        let place = put(PANEL.x - 28.0 - 150.0, y - 14.0);
        self.push("Another land", place, key, false, true, Button::NewSeed);
        let tip = "Type a number to play a land you know.";
        self.text(tip, put(x, y + 26.0), 13.0, FADED, Side::Left);
        let key = Vec2::new(PICTURE, 46.0) * s;
        let place = put(x, PANEL.y - 28.0 - 46.0);
        self.push("Lead them", place, key, true, true, Button::Begin);
    }

    /// The match that was left, if there is one.
    fn left(&mut self, menu: &Menu, at: Vec2) {
        let s = self.scale;
        let put = |x: f32, y: f32| at + Vec2::new(x, y) * s;
        match &menu.left {
            Left::Nothing => {
                let line = "Set a skirmish up, or just begin.";
                self.text(line, put(28.0, 112.0), 15.0, FADED, Side::Left);
            }
            Left::Match(outline) => {
                let key = Vec2::new(150.0, 40.0) * s;
                self.push("Go on", put(28.0, 92.0), key, true, true, Button::Continue);
                let seconds = outline.seconds();
                let line = format!(
                    "the match you left after {}:{:02}",
                    seconds / 60,
                    seconds % 60
                );
                self.text(&line, put(192.0, 103.0), 15.0, INK, Side::Left);
                let line = format!(
                    "{} land {}, {} tribes",
                    outline.setup.land.name(),
                    outline.setup.seed,
                    outline.setup.tribes()
                );
                self.text(&line, put(192.0, 123.0), 13.0, FADED, Side::Left);
            }
            Left::Refused(why) => {
                let line = "The match you left cannot go on:";
                self.text(line, put(28.0, 102.0), 15.0, BAD, Side::Left);
                let why = self.fitted(why, 13.0, 430.0 * s);
                self.text(&why, put(28.0, 122.0), 13.0, INK, Side::Left);
            }
        }
    }
}
