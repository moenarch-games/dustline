//! Who learns a profession: everybody who could, whoever is made for it first. The player decides.

use super::{Button, Choice, EDGE, FADED, GOLD, Hud, INK, LIT, Shown, Side, sex_mark};
use dustline_sim::body::{Attribute, counts_for};
use dustline_sim::{Person, Profession, Refusal};
use render_engine::glam::{Vec2, Vec4};

/// So many are shown at once.
const ROWS: usize = 13;

/// Who at the base can learn `trade`: those without a profession first, the most suited first.
pub fn candidates<'a>(shown: &Shown<'a>, trade: Profession) -> Vec<&'a Person> {
    let mut all: Vec<&Person> = shown
        .world
        .residents(shown.base)
        .filter(|p| shown.world.may_learn(p, trade).is_ok())
        .collect();
    let taught = |p: &Person| p.profession != Profession::Hand;
    all.sort_by(|a, b| {
        let better = b
            .attributes
            .suit(trade)
            .total_cmp(&a.attributes.suit(trade));
        taught(a).cmp(&taught(b)).then(better).then(a.id.cmp(&b.id))
    });
    all
}

/// An attribute as the panels write it: 100 is usual.
pub fn figure(value: f32) -> String {
    format!("{:.0}", value * 100.0)
}

impl Hud {
    pub(super) fn choosing(&mut self, shown: &Shown, trade: Profession) {
        let s = self.scale;
        let all = candidates(shown, trade);
        let row = 25.0 * s;
        let rows = all.len().clamp(1, ROWS);
        let panel = Vec2::new(690.0 * s, 114.0 * s + row * rows as f32);
        let at = Vec2::new((EDGE + 262.0 + 8.0) * s, 62.0 * s);
        self.panel(at, panel);
        self.rect(at, panel, 6.0, Vec4::new(0.012, 0.012, 0.013, 0.7));
        let title = format!("WHO LEARNS TO BE A {}?", trade.name().to_uppercase());
        let place = at + Vec2::new(14.0, 20.0) * s;
        self.text(&title, place, 16.0, INK, Side::Left);
        let close = at + Vec2::new(panel.x - 78.0 * s, 8.0 * s);
        let key = Vec2::new(64.0, 24.0) * s;
        self.push(
            "Close",
            close,
            key,
            false,
            true,
            Button::Choose(Choice::Trade(trade)),
        );
        let counts = counts_for(trade);
        let text = format!(
            "{} counts most, then {}: a tenth more of them gets a third more done. {}",
            counts[0].0.name(),
            counts[1].0.name().to_lowercase(),
            crate::words::lesson(shown.world.clan(shown.us), trade).unwrap_or(
                if shown
                    .world
                    .residents(shown.base)
                    .map(|p| shown.world.may_learn(p, trade))
                    .any(|may| matches!(may, Err(Refusal::NotOurWay | Refusal::Untrusted)))
                {
                    "Some may not learn it here."
                } else {
                    "Nobody is shut out."
                }
            )
        );
        let place = at + Vec2::new(14.0, 44.0) * s;
        self.text(&text, place, 13.0, FADED, Side::Left);
        if let Some(text) = crate::words::need(shown.world, shown.us, shown.base, trade) {
            let place = at + Vec2::new(14.0, 61.0) * s;
            self.text(&text, place, 13.0, INK, Side::Left);
        }
        // Attributes, how much they would get done, what else they are made for, what it costs.
        let column = |i: usize| 236.0 + 40.0 * i as f32;
        for (i, attribute) in Attribute::ALL.into_iter().enumerate() {
            let ink = if counts.iter().any(|(a, _)| *a == attribute) {
                GOLD
            } else {
                FADED
            };
            let name = attribute.short();
            let place = at + Vec2::new(column(i), 88.0) * s;
            self.text(name, place, 12.0, ink, Side::Right);
            let from = place - Vec2::new(34.0, 10.0) * s;
            let lines = [attribute.name(), attribute.purpose()];
            self.hint(from, Vec2::new(38.0, 20.0) * s, &lines);
        }
        for (x, title) in [(484.0, "DOES"), (600.0, "BETTER AS"), (676.0, "TAKES")] {
            let place = at + Vec2::new(x, 88.0) * s;
            self.text(title, place, 11.0, FADED, Side::Right);
        }
        if all.is_empty() {
            let place = at + Vec2::new(14.0 * s, 102.0 * s + row / 2.0);
            self.text("Nobody can learn now.", place, 14.0, FADED, Side::Left);
        }
        for (i, person) in all.iter().take(ROWS).enumerate() {
            let line = at + Vec2::new(6.0 * s, 100.0 * s + row * i as f32);
            let wide = Vec2::new(panel.x - 12.0 * s, row - 2.0 * s);
            if self.is_over(line, wide) {
                self.rect(line, wide, 3.0, LIT);
            }
            self.click(line, wide, Button::Teach(person.id, trade));
            let y = line.y + wide.y / 2.0;
            let put = |x: f32| Vec2::new(at.x + x * s, y);
            let (mark, color) = sex_mark(person);
            self.text(mark, put(20.0), 13.0, color, Side::Middle);
            let name = self.fitted(&person.name, 14.0, 104.0 * s);
            self.text(&name, put(34.0), 14.0, INK, Side::Left);
            // Whoever was taken from their people might run, but not from closed work.
            let runs = crate::words::flight(person);
            let now = match person.profession {
                _ if person.carrying.is_some() => "expecting",
                _ if runs.is_some() && !trade.is_closed() => "may run",
                _ if runs.is_some() => "captive",
                _ if !person.is_grown() => "a child",
                Profession::Hand => "",
                known => known.name(),
            };
            let ink = if now == "may run" { GOLD } else { FADED };
            self.text(now, put(142.0), 12.0, ink, Side::Left);
            if let Some(runs) = runs {
                let lines = [runs.as_str(), crate::words::holds(trade)];
                self.hint(line, Vec2::new(198.0 * s, wide.y), &lines);
            }
            for (i, attribute) in Attribute::ALL.into_iter().enumerate() {
                let value = person.attributes[attribute];
                let used = counts.iter().any(|(a, _)| *a == attribute);
                let ink = if used { INK } else { FADED };
                self.text(&figure(value), put(column(i)), 14.0, ink, Side::Right);
            }
            let gift = person.attributes.gift(trade);
            let ink = if gift > 1.1 { GOLD } else { INK };
            let does = crate::words::gift(person, trade);
            self.text(&does, put(484.0), 15.0, ink, Side::Right);
            // What the tribe gives up by teaching them this.
            let better = Profession::TRADES
                .into_iter()
                .filter(|other| shown.world.allows_trade(person, *other))
                .max_by(|a, b| {
                    let gift = |t: &Profession| person.attributes.gift(*t);
                    gift(a).total_cmp(&gift(b))
                })
                .filter(|other| person.attributes.gift(*other) > gift + 0.05);
            if let Some(other) = better {
                let text = format!(
                    "{} {}",
                    other.name().to_lowercase(),
                    crate::words::gift(person, other)
                );
                self.text(&text, put(600.0), 12.0, FADED, Side::Right);
            }
            let terms = shown.world.terms(person.id, trade);
            let mut cost = format!("{:.0} s", terms.seconds);
            if terms.scrap > 0.0 {
                cost += &format!(", {:.0} scrap", terms.scrap);
            }
            self.text(&cost, put(676.0), 12.0, FADED, Side::Right);
        }
        if all.len() > ROWS {
            let more = format!("and {} more", all.len() - ROWS);
            let place = at + Vec2::new(14.0 * s, panel.y - 8.0 * s);
            self.text(&more, place, 12.0, FADED, Side::Left);
        }
    }
}
