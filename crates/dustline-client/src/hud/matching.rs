//! Who becomes a couple: everybody somebody could have children with, and what those would be like.

use super::choosing::figure;
use super::{Button, Choice, EDGE, FADED, GOLD, Hud, INK, LIT, Shown, Side, sex_mark};
use dustline_sim::body::{Attribute, Attributes};
use dustline_sim::{Person, PersonId, Sex};
use render_engine::glam::{Vec2, Vec4};

/// So many are shown at once.
const ROWS: usize = 13;

/// Whom `who` could be with, those first whose children would be good at something.
pub fn partners<'a>(shown: &Shown<'a>, who: PersonId) -> Vec<&'a Person> {
    let world = shown.world;
    let mut all: Vec<&Person> = world
        .residents(world.people[who.index()].base)
        .filter(|p| world.may_unite(shown.us, who, p.id).is_ok())
        .collect();
    let promise = |p: &Person| world.promise(who, p.id).1;
    all.sort_by(|a, b| promise(b).total_cmp(&promise(a)).then(a.id.cmp(&b.id)));
    all
}

/// What the children of `a` and `b` have on average, daughters and sons together.
fn children(a: &Person, b: &Person) -> impl Fn(Attribute) -> f32 {
    let (mother, father) = if a.sex == Sex::Woman { (a, b) } else { (b, a) };
    let both =
        Sex::ALL.map(|sex| Attributes::expected(sex, &mother.attributes, &father.attributes));
    move |attribute| both.iter().map(|c| c[attribute]).sum::<f32>() / 2.0
}

impl Hud {
    pub(super) fn matching(&mut self, shown: &Shown, who: PersonId) {
        let s = self.scale;
        let world = shown.world;
        let one = &world.people[who.index()];
        let all = partners(shown, who);
        let row = 25.0 * s;
        let rows = all.len().clamp(1, ROWS);
        let panel = Vec2::new(598.0 * s, 98.0 * s + row * rows as f32);
        let at = Vec2::new((EDGE + 262.0 + 8.0) * s, 62.0 * s);
        self.panel(at, panel);
        self.rect(at, panel, 6.0, Vec4::new(0.012, 0.012, 0.013, 0.7));
        let title = format!("A PARTNER FOR {}?", one.name.to_uppercase());
        let place = at + Vec2::new(14.0, 20.0) * s;
        self.text(&title, place, 16.0, INK, Side::Left);
        let close = at + Vec2::new(panel.x - 78.0 * s, 8.0 * s);
        let key = Vec2::new(64.0, 24.0) * s;
        let toggle = Button::Choose(Choice::Partner(who));
        self.push("Close", close, key, false, true, toggle);
        let text =
            "What their children would have on average. Couples stay together until one is gone.";
        let place = at + Vec2::new(14.0, 44.0) * s;
        self.text(text, place, 13.0, FADED, Side::Left);
        let column = |i: usize| 214.0 + 40.0 * i as f32;
        for (i, attribute) in Attribute::ALL.into_iter().enumerate() {
            let place = at + Vec2::new(column(i), 72.0) * s;
            self.text(attribute.short(), place, 12.0, FADED, Side::Right);
            let from = place - Vec2::new(34.0, 10.0) * s;
            let lines = [attribute.name(), attribute.purpose()];
            self.hint(from, Vec2::new(38.0, 20.0) * s, &lines);
        }
        let place = at + Vec2::new(584.0, 72.0) * s;
        self.text("CHILDREN WOULD MAKE", place, 11.0, FADED, Side::Right);
        if all.is_empty() {
            let place = at + Vec2::new(14.0 * s, 86.0 * s + row / 2.0);
            let text = "Nobody in this camp is single, of age and not close kin.";
            self.text(text, place, 14.0, FADED, Side::Left);
        }
        for (i, person) in all.iter().take(ROWS).enumerate() {
            let line = at + Vec2::new(6.0 * s, 84.0 * s + row * i as f32);
            let wide = Vec2::new(panel.x - 12.0 * s, row - 2.0 * s);
            if self.is_over(line, wide) {
                self.rect(line, wide, 3.0, LIT);
            }
            self.click(line, wide, Button::Introduce(who, person.id));
            let y = line.y + wide.y / 2.0;
            let put = |x: f32| Vec2::new(at.x + x * s, y);
            let (mark, color) = sex_mark(person);
            self.text(mark, put(20.0), 13.0, color, Side::Middle);
            let name = self.fitted(&person.name, 14.0, 130.0 * s);
            self.text(&name, put(34.0), 14.0, INK, Side::Left);
            let children = children(one, person);
            for (i, attribute) in Attribute::ALL.into_iter().enumerate() {
                let value = children(attribute);
                let ink = match value {
                    v if v > 1.08 => GOLD,
                    v if v < 0.92 => FADED,
                    _ => INK,
                };
                self.text(&figure(value), put(column(i)), 14.0, ink, Side::Right);
            }
            let (trade, suit) = world.promise(who, person.id);
            let text = format!("{}s, {}", trade.name().to_lowercase(), figure(suit));
            self.text(&text, put(584.0), 14.0, INK, Side::Right);
        }
        if all.len() > ROWS {
            let more = format!("and {} more", all.len() - ROWS);
            let place = at + Vec2::new(14.0 * s, panel.y - 8.0 * s);
            self.text(&more, place, 12.0, FADED, Side::Left);
        }
    }
}
