//! What the panels are made of: text, bars, keys and the hints that come up over them.

use super::{Button, FADED, GOLD, Hud, INK, LIT, PANEL, RAISED, Region, Side, TROUGH};
use crate::ui::{self, CAP_HEIGHT, Item, advance};
use render_engine::glam::{Vec2, Vec4};

impl Hud {
    pub(super) fn rect(&mut self, at: Vec2, size: Vec2, radius: f32, color: Vec4) {
        self.items.push(Item::Rect {
            position: at,
            size,
            radius: radius * self.scale,
            color,
        });
    }

    pub(super) fn outline(&mut self, at: Vec2, size: Vec2, color: Vec4) {
        let t = (1.5 * self.scale).max(1.0);
        self.rect(at, Vec2::new(size.x, t), 0.0, color);
        self.rect(
            at + Vec2::Y * (size.y - t),
            Vec2::new(size.x, t),
            0.0,
            color,
        );
        self.rect(at, Vec2::new(t, size.y), 0.0, color);
        self.rect(
            at + Vec2::X * (size.x - t),
            Vec2::new(t, size.y),
            0.0,
            color,
        );
    }

    /// A square around `at`, `side` layout pixels wide.
    pub(super) fn dot(&mut self, at: Vec2, side: f32, color: Vec4) {
        let side = Vec2::splat(side * self.scale);
        self.rect(at - side / 2.0, side, 0.0, color);
    }

    /// `text` with its capitals centred on `at.y`.
    pub(super) fn text(&mut self, text: &str, at: Vec2, size: f32, color: Vec4, side: Side) {
        let size = (size * self.scale).round();
        let shift = match side {
            Side::Left => 0.0,
            Side::Middle => advance(text, size) / 2.0,
            Side::Right => advance(text, size),
        };
        let pen = Vec2::new(at.x - shift, at.y + size * CAP_HEIGHT / 2.0).round();
        self.items.extend(ui::glyphs(text, pen, size, color));
    }

    /// `text`, cut to `wide` frame pixels.
    pub(super) fn fitted(&self, text: &str, size: f32, wide: f32) -> String {
        let size = (size * self.scale).round();
        if advance(text, size) <= wide {
            return text.to_owned();
        }
        let mut cut = text.to_owned();
        while !cut.is_empty() && advance(&cut, size) + size * 0.7 > wide {
            cut.pop();
        }
        format!("{}...", cut.trim_end())
    }

    /// `text` in lines of at most `wide` frame pixels.
    pub(super) fn broken(&self, text: &str, size: f32, wide: f32) -> Vec<String> {
        let size = (size * self.scale).round();
        let mut lines: Vec<String> = Vec::new();
        for word in text.split(' ') {
            match lines.last_mut() {
                Some(line) if advance(&format!("{line} {word}"), size) <= wide => {
                    line.push(' ');
                    line.push_str(word);
                }
                _ => lines.push(word.to_owned()),
            }
        }
        lines
    }

    pub(super) fn click(&mut self, at: Vec2, size: Vec2, button: Button) {
        self.regions.push(Region {
            from: at,
            to: at + size,
            button,
        });
    }

    pub(super) fn is_over(&self, at: Vec2, size: Vec2) -> bool {
        self.pointer.cmpge(at).all() && self.pointer.cmplt(at + size).all()
    }

    pub(super) fn panel(&mut self, at: Vec2, size: Vec2) {
        self.rect(at, size, 6.0, PANEL);
        self.click(at, size, Button::Panel);
    }

    /// `share` of a bar.
    pub(super) fn bar(&mut self, at: Vec2, size: Vec2, share: f32, color: Vec4) {
        self.rect(at, size, 2.0, TROUGH);
        let filled = Vec2::new((size.x * share.clamp(0.0, 1.0)).max(1.0), size.y);
        self.rect(at, filled, 2.0, color);
    }

    /// A key that says `label`; `on` marks it as chosen, and only an `able` one does anything.
    pub(super) fn push(
        &mut self,
        label: &str,
        at: Vec2,
        size: Vec2,
        on: bool,
        able: bool,
        button: Button,
    ) {
        let over = able && self.is_over(at, size);
        let color = match (able, over) {
            (true, true) => LIT,
            (true, false) => RAISED,
            (false, _) => RAISED * Vec4::new(0.5, 0.5, 0.5, 0.9),
        };
        self.rect(at, size, 4.0, color);
        if on {
            let mark = Vec2::new(size.x, 2.5 * self.scale);
            self.rect(at + Vec2::Y * (size.y - mark.y), mark, 1.0, GOLD);
        }
        let color = match (able, on) {
            (true, true) => GOLD,
            (true, false) => INK,
            _ => FADED,
        };
        self.text(label, at + size / 2.0, 14.0, color, Side::Middle);
        // One that cannot be used still says why when it is clicked.
        self.click(at, size, button);
    }

    /// Shows `lines` while the pointer is over the rectangle.
    pub(super) fn hint(&mut self, at: Vec2, size: Vec2, lines: &[&str]) {
        if self.is_over(at, size) {
            let lines = lines.iter().map(|line| (*line).to_owned()).collect();
            self.tip = Some((at, size, lines));
        }
    }

    /// Beside what it explains, so that it covers none of the keys next to it.
    pub(super) fn show_tip(&mut self, size: Vec2) {
        let Some((from, of, lines)) = self.tip.take() else {
            return;
        };
        let s = self.scale;
        let text = (14.0 * s).round();
        let wide = lines
            .iter()
            .map(|line| advance(line, text))
            .fold(0.0, f32::max);
        let panel = Vec2::new(wide + 20.0 * s, lines.len() as f32 * 19.0 * s + 11.0 * s);
        let mut at = Vec2::new(from.x, from.y + of.y + 5.0 * s);
        if from.y > size.y / 2.0 {
            at.y = from.y - panel.y - 5.0 * s;
        }
        at.x = at.x.min(size.x - panel.x - 4.0 * s).max(0.0);
        self.rect(at, panel, 5.0, Vec4::new(0.03, 0.03, 0.032, 0.97));
        self.outline(at, panel, Vec4::new(0.25, 0.22, 0.17, 1.0));
        for (i, line) in lines.iter().enumerate() {
            let place = at + Vec2::new(10.0, 15.0 + 19.0 * i as f32) * s;
            self.text(line, place, 14.0, INK, Side::Left);
        }
    }
}
