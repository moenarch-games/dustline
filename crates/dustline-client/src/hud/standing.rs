//! How every tribe is doing, in a line each.

use super::{Button, EDGE, FADED, GOLD, Hud, INK, LIT, Shown, Side};
use crate::stage::banner;
use crate::words;
use render_engine::glam::{Vec2, Vec4};

/// The people of an enemy as somebody would count them from afar.
fn about(people: usize) -> String {
    match people {
        0..=4 => people.to_string(),
        _ => format!("~{}", (people + 2) / 5 * 5),
    }
}

impl Hud {
    /// Draws the tribes under the clock; where the next panel may begin.
    pub(super) fn standings(&mut self, shown: &Shown, size: Vec2) -> f32 {
        let s = self.scale;
        let world = shown.world;
        let standings = world.standings();
        let row = Vec2::new(272.0, 23.0) * s;
        let at = Vec2::new(size.x - row.x - EDGE * s, 56.0 * s);
        let high = row.y * standings.len() as f32 + 24.0 * s;
        self.panel(at, Vec2::new(row.x, high));
        for (x, title, side) in [
            (12.0, "TRIBE", Side::Left),
            (168.0, "PEOPLE", Side::Right),
            (182.0, "HOLDS", Side::Left),
        ] {
            let place = at + Vec2::new(x, 12.0) * s;
            self.text(title, place, 11.0, FADED, side);
        }
        for (i, standing) in standings.iter().enumerate() {
            let ours = standing.tribe == shown.us;
            let line = at + Vec2::new(0.0, 21.0 * s + row.y * i as f32);
            let y = line.y + row.y / 2.0 - s;
            let put = |x: f32| Vec2::new(at.x + x * s, y);
            let color = banner(standing.tribe);
            if self.is_over(line, row) {
                let inside = Vec2::new(row.x - 8.0 * s, row.y - 2.0 * s);
                self.rect(line + Vec2::X * 4.0 * s, inside, 4.0, LIT);
            }
            let name = standing.tribe.name();
            if standing.defeat.is_some() {
                let dim = color * Vec4::new(0.35, 0.35, 0.35, 1.0);
                self.dot(put(17.0), 9.0, dim);
                self.text(name, put(28.0), 14.0, FADED, Side::Left);
                self.text("beaten", put(168.0), 13.0, FADED, Side::Right);
                continue;
            }
            self.dot(put(17.0), 9.0, color);
            self.text(name, put(28.0), 14.0, INK, Side::Left);
            let people = if ours {
                standing.people.to_string()
            } else {
                about(standing.people)
            };
            self.text(&people, put(168.0), 14.0, INK, Side::Right);
            // Their own sites are no news; the contested ones are.
            let held: Vec<u32> = standing
                .sites
                .iter()
                .copied()
                .filter(|site| world.sites[*site as usize].is_contested())
                .collect();
            for (j, _) in held.iter().take(7).enumerate() {
                self.dot(put(187.0 + 12.0 * j as f32), 8.0, GOLD);
            }
            if held.is_empty() {
                self.text("–", put(182.0), 13.0, FADED, Side::Left);
            }
            let who = match (
                ours,
                i.checked_sub(1).and_then(|i| world.setup.rivals.get(i)),
            ) {
                (true, _) | (_, None) => "Your tribe".to_owned(),
                (false, Some(skill)) => {
                    format!("{name} plays at the level {}", skill.name().to_lowercase())
                }
            };
            let camps = match standing.bases {
                0 => "no camp".to_owned(),
                1 => "one camp".to_owned(),
                n => format!("{n} camps"),
            };
            let vehicles = match standing.vehicles {
                1 => "one vehicle".to_owned(),
                n => format!("{n} vehicles"),
            };
            let holds = if held.is_empty() {
                "Holds no site but its own".to_owned()
            } else {
                let names: Vec<String> = held.iter().map(|i| words::site(world, *i)).collect();
                format!("Holds {}", names.join(", "))
            };
            self.hint(line, row, &[&who, &format!("{camps}, {vehicles}"), &holds]);
            if let Some(base) = world.bases_of(standing.tribe).next() {
                self.click(line, row, Button::Visit(base.at));
            }
        }
        at.y + high + 7.0 * s
    }
}

#[cfg(test)]
mod tests {
    use super::about;

    #[test]
    fn enemies_are_counted_in_fives() {
        assert_eq!(about(3), "3");
        assert_eq!(about(29), "~30");
        assert_eq!(about(42), "~40");
        assert_eq!(about(43), "~45");
    }
}
