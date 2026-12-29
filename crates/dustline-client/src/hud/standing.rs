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
        let standings = world.standings(shown.us);
        let row = Vec2::new(272.0, 23.0) * s;
        let at = Vec2::new(size.x - row.x - EDGE * s, 56.0 * s);
        let high = row.y * standings.len() as f32 + 54.0 * s;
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
            let color = standing.clan.map_or(FADED, banner);
            if self.is_over(line, row) {
                let inside = Vec2::new(row.x - 8.0 * s, row.y - 2.0 * s);
                self.rect(line + Vec2::X * 4.0 * s, inside, 4.0, LIT);
            }
            let name = standing.clan.map_or("Strangers", |clan| clan.name());
            if standing.defeat.is_some() {
                let dim = color * Vec4::new(0.35, 0.35, 0.35, 1.0);
                self.dot(put(17.0), 9.0, dim);
                self.text(name, put(28.0), 14.0, FADED, Side::Left);
                self.text("beaten", put(168.0), 13.0, FADED, Side::Right);
                continue;
            }
            self.dot(put(17.0), 9.0, color);
            self.text(name, put(28.0), 14.0, INK, Side::Left);
            let old = standing.count.is_some_and(|count| count.age > 60.0);
            let people = match standing.count {
                Some(count) if ours => count.people.to_string(),
                Some(count) if count.exact => about(count.people),
                Some(count) => format!("{}+", count.people),
                None => "?".to_owned(),
            };
            let ink = if old { FADED } else { INK };
            self.text(&people, put(168.0), 14.0, ink, Side::Right);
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
                (false, Some(rival)) => {
                    let level = rival.skill.name().to_lowercase();
                    format!("{name}, led at the level {level}")
                }
            };
            let camps = match standing.bases {
                0 => "no camp".to_owned(),
                1 => "one camp".to_owned(),
                n => format!("{n} camps"),
            };
            let count = match standing.count {
                None => "Nobody of ours has seen their camp".to_owned(),
                Some(count) => {
                    let when = match count.age {
                        age if ours || age < 5.0 => String::new(),
                        age => format!(", {} ago", words::while_ago(age)),
                    };
                    let least = if count.exact { "" } else { "at least " };
                    let (soldiers, vehicles) = (count.soldiers, count.vehicles);
                    format!("{camps}, {least}{soldiers} soldiers, {vehicles} vehicles{when}")
                }
            };
            let holds = if held.is_empty() {
                "Holds no site we know of".to_owned()
            } else {
                let names: Vec<String> = held.iter().map(|i| words::site(world, *i)).collect();
                format!("Holds {}", names.join(", "))
            };
            let mut lines = vec![who.as_str(), &count, &holds];
            let lore = standing.clan.map(|clan| clan.lore());
            match &lore {
                Some(lore) => {
                    lines.extend([lore.idea, lore.strength[0], lore.strength[1]]);
                    lines.extend([lore.price[0], lore.price[1], lore.only]);
                    if !ours {
                        lines.push(lore.fights);
                    }
                }
                None => lines.push("Who they are is learned by seeing something of theirs."),
            }
            if !ours && world.view(shown.us).quarter(standing.tribe) == Some(false) {
                lines.push("They spare nobody now: our people fight back with what they have.");
            }
            self.hint(line, row, &lines);
            let camp = if ours {
                world.bases_of(shown.us).next().map(|base| base.at)
            } else {
                let mut camps = world.view(shown.us).camps();
                camps
                    .find(|camp| camp.tribe == standing.tribe)
                    .map(|camp| camp.at)
            };
            if let Some(at) = camp {
                self.click(line, row, Button::Visit(at));
            }
        }
        // How we treat them.
        let give = world.tribes[shown.us.index()].quarter;
        let key = Vec2::new(row.x - 20.0 * s, 22.0 * s);
        let place = at + Vec2::new(10.0 * s, high - 27.0 * s);
        let label = if give {
            "We give quarter: camps yield"
        } else {
            "We give no quarter: camps burn"
        };
        self.push(label, place, key, !give, true, Button::Quarter(!give));
        self.hint(
            place,
            key,
            &[
                "With quarter our people spare who does not fight, and are not shot at by them. Three soldiers",
                "(marksmen do not count) take a camp where nobody can fight in 15 s: people, buildings and stores.",
                "The more of theirs died, the longer they miss their own, and without food they leave.",
                "Out on the land whoever none of their fighters is near gives up to ours, with truck and load.",
                "Without quarter everybody and everything is shot at, all of them fight, and only children come to us.",
            ],
        );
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
