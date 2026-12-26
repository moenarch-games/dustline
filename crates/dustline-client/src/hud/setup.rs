//! The screen before a match: whom the player leads, the land, the enemies, the seed, and the match that was left.

use super::{BAD, Button, FADED, GOLD, GOOD, Hud, INK, RAISED, Shown, Side};
use crate::menu::{Left, Menu};
use crate::stage::banner;
use dustline_sim::land::LandSize;
use dustline_sim::{Clan, Difficulty, FogOfWar};
use render_engine::glam::{Vec2, Vec4};

/// The panel in layout pixels, and the window in it to the camp of the chosen tribe.
const PANEL: Vec2 = Vec2::new(1090.0, 660.0);
const PICTURE: (Vec2, Vec2) = (Vec2::new(486.0, 84.0), Vec2::new(576.0, 268.0));
/// The land's picture.
const CHART: f32 = 146.0;
const NEXT: &str = "Click for the next people.";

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
            .max((size.x / 1200.0).min(size.y / 690.0).min(1.6))
            .min(size.x / (PANEL.x + 16.0))
            .min(size.y / (PANEL.y + 16.0));
        let s = self.scale;
        self.click(Vec2::ZERO, size, Button::Panel);
        let at = ((size - PANEL * s) / 2.0).round();
        // The panel leaves a window through which the chosen tribe's camp is seen as it will be.
        let (hole, open) = PICTURE;
        for (from, to) in [
            (Vec2::ZERO, Vec2::new(PANEL.x, hole.y)),
            (Vec2::new(0.0, hole.y), Vec2::new(hole.x, hole.y + open.y)),
            (
                Vec2::new(hole.x + open.x, hole.y),
                Vec2::new(PANEL.x, hole.y + open.y),
            ),
            (Vec2::new(0.0, hole.y + open.y), PANEL),
        ] {
            let (from, to) = ((at + from * s).round(), (at + to * s).round());
            self.rect(from, to - from, 0.0, Vec4::new(0.012, 0.012, 0.013, 0.94));
        }
        let hole = ((at + hole * s).round(), (open * s).round());
        self.window = Some(hole);
        let clan = menu.setup.clan;
        self.outline(hole.0, hole.1, banner(clan));
        let put = |x: f32, y: f32| at + Vec2::new(x, y) * s;
        self.text("DUSTLINE", put(28.0, 34.0), 32.0, GOLD, Side::Left);
        let line = "The wasteland cannot feed them all. Be the last tribe standing.";
        self.text(line, put(28.0, 62.0), 15.0, INK, Side::Left);
        self.left(menu, at);
        self.lands(menu, at);
        self.enemies(menu, at);
        self.sights(menu, at);
        self.own(menu, at);

        // The land as it will be.
        let picture = put(28.0, PANEL.y - 28.0 - CHART);
        self.rect(
            picture - Vec2::splat(3.0 * s),
            Vec2::splat((CHART + 6.0) * s),
            2.0,
            RAISED,
        );
        self.chart(shown, picture, (CHART * s).round(), 48);
        let (x, y) = (28.0 + CHART + 18.0, PANEL.y - 28.0 - CHART + 12.0);
        self.text("LAND NUMBER", put(x, y), 13.0, FADED, Side::Left);
        let seed = menu.setup.seed.to_string();
        self.text(&seed, put(x + 98.0, y), 20.0, INK, Side::Left);
        let tip = "Type a number to play a land you know.";
        self.text(tip, put(x, y + 26.0), 13.0, FADED, Side::Left);
        let key = Vec2::new(150.0, 30.0) * s;
        let place = put(x, y + 44.0);
        self.push("Another land", place, key, false, true, Button::NewSeed);
    }

    fn lands(&mut self, menu: &Menu, at: Vec2) {
        let s = self.scale;
        let put = |x: f32, y: f32| at + Vec2::new(x, y) * s;
        self.text("LAND", put(28.0, 152.0), 13.0, FADED, Side::Left);
        for (i, land) in LandSize::ALL.into_iter().enumerate() {
            let place = put(28.0 + 144.0 * i as f32, 164.0);
            let key = Vec2::new(136.0, 30.0) * s;
            let on = menu.setup.land == land;
            self.push(land.name(), place, key, on, true, Button::Land(land));
            let most = land.tribes();
            let tip = format!("{:.0} m wide, for up to {most} tribes", land.metres());
            self.hint(place, key, &[&tip]);
        }
    }

    /// Who the others are and how well they are led.
    fn enemies(&mut self, menu: &Menu, at: Vec2) {
        let s = self.scale;
        let put = |x: f32, y: f32| at + Vec2::new(x, y) * s;
        self.text("AGAINST", put(28.0, 218.0), 13.0, FADED, Side::Left);
        for (i, rival) in menu.setup.rivals.iter().enumerate() {
            let y = 244.0 + 36.0 * i as f32;
            let color = rival.clan.map_or(FADED, banner);
            self.dot(put(35.0, y), 12.0, color);
            let place = put(50.0, y - 15.0);
            let key = Vec2::new(122.0, 30.0) * s;
            let name = rival.clan.map_or("Drawn", |clan| clan.name());
            let button = Button::Against(i as u8);
            self.push(name, place, key, false, true, button);
            match rival.clan.map(|clan| clan.lore()) {
                Some(lore) => self.hint(place, key, &[lore.idea, lore.fights, NEXT]),
                None => self.hint(place, key, &["You will not know who they are.", NEXT]),
            }
            for (j, level) in Difficulty::ALL.into_iter().enumerate() {
                let place = put(182.0 + 94.0 * j as f32, y - 15.0);
                let key = Vec2::new(90.0, 30.0) * s;
                let button = Button::Skill(i as u8, level);
                self.push(level.name(), place, key, rival.skill == level, true, button);
                self.hint(
                    place,
                    key,
                    &[
                        meaning(level),
                        "Whatever the level, a leader has nothing for free.",
                    ],
                );
            }
        }
        let y = 230.0 + 36.0 * menu.setup.rivals.len() as f32;
        let key = Vec2::new(150.0, 28.0) * s;
        let mut x = 28.0;
        if menu.has_room() {
            let button = Button::MoreRivals;
            self.push("Another enemy", put(x, y), key, false, true, button);
            x += 158.0;
        }
        if menu.setup.rivals.len() > 1 {
            let button = Button::FewerRivals;
            self.push("One fewer", put(x, y), key, false, true, button);
        }
    }

    fn sights(&mut self, menu: &Menu, at: Vec2) {
        let s = self.scale;
        let put = |x: f32, y: f32| at + Vec2::new(x, y) * s;
        self.text("SIGHT", put(28.0, 424.0), 13.0, FADED, Side::Left);
        for (i, fog) in FogOfWar::ALL.into_iter().enumerate() {
            let place = put(28.0 + 144.0 * i as f32, 436.0);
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
    }

    /// Whom the player leads: what they are good at, and what it costs them.
    fn own(&mut self, menu: &Menu, at: Vec2) {
        let s = self.scale;
        let put = |x: f32, y: f32| at + Vec2::new(x, y) * s;
        let (left, wide) = (PICTURE.0.x, PICTURE.1.x);
        self.text("YOU LEAD", put(left, 26.0), 13.0, FADED, Side::Left);
        for (i, clan) in Clan::ALL.into_iter().enumerate() {
            let step = (wide + 6.0) / Clan::ALL.len() as f32;
            let place = put(left + step * i as f32, 40.0);
            let key = Vec2::new(step - 6.0, 34.0) * s;
            let on = menu.setup.clan == clan;
            self.push(clan.name(), place, key, on, true, Button::Lead(clan));
            let mark = Vec2::new(key.x, 3.0 * s);
            self.rect(place, mark, 1.0, banner(clan));
            self.hint(place, key, &[clan.lore().idea]);
        }
        let lore = menu.setup.clan.lore();
        let below = PICTURE.0.y + PICTURE.1.y;
        let mut y = below + 22.0;
        self.text(lore.idea, put(left, y), 16.0, INK, Side::Left);
        y += 27.0;
        let own = [lore.only];
        let custom = [lore.custom];
        let blocks: [(&str, &[&str], Vec4); 4] = [
            ("Strong", &lore.strength, GOOD),
            ("Only theirs", &own, banner(menu.setup.clan)),
            ("The price", &lore.price, BAD),
            ("Custom", &custom, FADED),
        ];
        for (title, lines, color) in blocks {
            self.text(title, put(left, y), 13.0, color, Side::Left);
            for line in lines {
                for part in self.broken(line, 14.0, (wide - 82.0) * s) {
                    self.text(&part, put(left + 82.0, y), 14.0, INK, Side::Left);
                    y += 18.0;
                }
            }
            y += 6.0;
        }
        let key = Vec2::new(wide, 42.0) * s;
        let place = put(left, PANEL.y - 28.0 - 42.0);
        let label = format!("Lead the {}", menu.setup.clan.name());
        self.push(&label, place, key, true, true, Button::Begin);
    }

    /// The match that was left, if there is one.
    fn left(&mut self, menu: &Menu, at: Vec2) {
        let s = self.scale;
        let put = |x: f32, y: f32| at + Vec2::new(x, y) * s;
        match &menu.left {
            Left::Nothing => {
                let line = "Set a skirmish up, or just begin.";
                self.text(line, put(28.0, 106.0), 15.0, FADED, Side::Left);
            }
            Left::Match(outline) => {
                let key = Vec2::new(150.0, 40.0) * s;
                self.push("Go on", put(28.0, 86.0), key, true, true, Button::Continue);
                let seconds = outline.seconds();
                let line = format!(
                    "the match you left after {}:{:02}",
                    seconds / 60,
                    seconds % 60
                );
                self.text(&line, put(192.0, 97.0), 15.0, INK, Side::Left);
                let line = format!(
                    "the {} on {} land {}, {} tribes",
                    outline.setup.clan.name(),
                    outline.setup.land.name().to_lowercase(),
                    outline.setup.seed,
                    outline.setup.tribes()
                );
                self.text(&line, put(192.0, 117.0), 13.0, FADED, Side::Left);
            }
            Left::Refused(why) => {
                let line = "The match you left cannot go on:";
                self.text(line, put(28.0, 97.0), 15.0, BAD, Side::Left);
                let why = self.fitted(why, 13.0, 430.0 * s);
                self.text(&why, put(28.0, 117.0), 13.0, INK, Side::Left);
            }
        }
    }
}
