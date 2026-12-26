//! The keys, over the shared `input-bindings` runtime: the action catalog with its default
//! strokes, physical keys in, held actions and presses out. Dragging and the wheel are analog
//! and go to the camera directly ([`crate::game`]).

use input_bindings_core::{
    ActionDefinition, ActionRegistry, Binding, DeviceClass, InputRuntime, InputRuntimeOptions,
    InputStroke, KeyMatch, KeyStroke, Modifiers, RepeatPolicy, RuntimeActionPhase, RuntimeDecision,
    SemanticControlState, WhenExpr,
};
use winit::keyboard::KeyCode;

pub const PAN_AHEAD: &str = "camera.panAhead";
pub const PAN_BACK: &str = "camera.panBack";
pub const PAN_LEFT: &str = "camera.panLeft";
pub const PAN_RIGHT: &str = "camera.panRight";
pub const TURN_LEFT: &str = "camera.turnLeft";
pub const TURN_RIGHT: &str = "camera.turnRight";
pub const ZOOM_IN: &str = "camera.zoomIn";
pub const ZOOM_OUT: &str = "camera.zoomOut";
pub const HOME: &str = "camera.home";
pub const PAUSE: &str = "time.pause";
pub const FASTER: &str = "time.faster";
pub const SLOWER: &str = "time.slower";
pub const PEOPLE: &str = "panel.people";
pub const HELP: &str = "panel.help";
pub const CANCEL: &str = "game.cancel";
pub const SOLDIERS: &str = "select.soldiers";
pub const NEXT_IDLE: &str = "select.nextIdle";
pub const HOLD: &str = "order.hold";
pub const FALL_BACK: &str = "order.fallBack";
pub const RELEASE: &str = "order.release";
pub const ESCORT: &str = "order.escort";
pub const TURN_BUILDING: &str = "build.turn";
/// Selecting squad 1 to 9; with Shift the selected people become it.
pub const SQUAD: &str = "squad.select";
pub const FORM_SQUAD: &str = "squad.form";

const CATALOG: [(&str, &str, &[&str]); 22] = [
    (PAN_AHEAD, "Move the camera ahead", &["KeyW", "ArrowUp"]),
    (PAN_BACK, "Move the camera back", &["KeyS", "ArrowDown"]),
    (PAN_LEFT, "Move the camera left", &["KeyA", "ArrowLeft"]),
    (PAN_RIGHT, "Move the camera right", &["KeyD", "ArrowRight"]),
    (TURN_LEFT, "Turn the camera left", &["KeyQ"]),
    (TURN_RIGHT, "Turn the camera right", &["KeyE"]),
    (ZOOM_IN, "Closer", &["Equal", "NumpadAdd"]),
    (ZOOM_OUT, "Farther", &["Minus", "NumpadSubtract"]),
    (HOME, "Look at the base", &["KeyC"]),
    (PAUSE, "Pause", &["Space"]),
    (FASTER, "Faster", &["Period"]),
    (SLOWER, "Slower", &["Comma"]),
    (PEOPLE, "Everybody", &["KeyP"]),
    (HELP, "Help", &["KeyH"]),
    (CANCEL, "Cancel, or select nothing", &["Escape"]),
    (SOLDIERS, "Select all soldiers", &["KeyF"]),
    (NEXT_IDLE, "Next idle person", &["KeyI"]),
    (HOLD, "Guard this place", &["KeyG"]),
    (FALL_BACK, "Fall back to the nearest camp", &["KeyB"]),
    (RELEASE, "Back to work", &["KeyX"]),
    (ESCORT, "Escort", &["KeyT"]),
    (TURN_BUILDING, "Turn the building", &["KeyR"]),
];

/// Keys resolve at once; nothing in the catalog waits for a second stroke.
const NO_CLOCK_MS: u64 = 0;

fn key(code: &str) -> InputStroke {
    chord(code, false)
}

fn chord(code: &str, shift: bool) -> InputStroke {
    InputStroke::Keyboard(KeyStroke {
        key: KeyMatch::Physical {
            value: code.to_owned(),
        },
        modifiers: Modifiers {
            shift,
            ..Modifiers::default()
        },
    })
}

/// Every action with its title and its default strokes.
fn actions() -> Vec<(String, String, Vec<InputStroke>)> {
    let mut all: Vec<_> = CATALOG
        .iter()
        .map(|&(id, title, keys)| {
            let keys = keys.iter().map(|code| key(code)).collect();
            (id.to_owned(), title.to_owned(), keys)
        })
        .collect();
    for squad in 1..=9 {
        let code = format!("Digit{squad}");
        for (id, title, shift) in [
            (SQUAD, "Select squad", false),
            (FORM_SQUAD, "The selected become squad", true),
        ] {
            all.push((
                format!("{id}{squad}"),
                format!("{title} {squad}"),
                vec![chord(&code, shift)],
            ));
        }
    }
    all
}

/// The squad an action of the family `id` means.
pub fn squad_of(id: &str, action: &str) -> Option<u8> {
    action.strip_prefix(id)?.parse().ok()
}

fn registry() -> ActionRegistry {
    ActionRegistry {
        actions: actions()
            .into_iter()
            .map(|(id, title, strokes)| ActionDefinition {
                title,
                description: None,
                category_path: vec![id.split('.').next().unwrap_or(&id).to_owned()],
                repeat_policy: RepeatPolicy::Never,
                allowed_devices: vec![DeviceClass::Keyboard],
                defaults: strokes
                    .into_iter()
                    .enumerate()
                    .map(|(i, stroke)| Binding {
                        id: format!("{id}.{i}"),
                        action: id.clone(),
                        sequence: vec![stroke],
                        when: WhenExpr::Always,
                        priority: 0,
                    })
                    .collect(),
                provenance: None,
                id,
            })
            .collect(),
    }
}

pub struct Controls {
    runtime: InputRuntime,
    held: SemanticControlState,
    pressed: Vec<String>,
}

impl Controls {
    pub fn new() -> Self {
        let runtime = InputRuntime::new(registry(), None, InputRuntimeOptions::default());
        let report = runtime.validation_report();
        assert!(
            report.valid && report.diagnostics.is_empty(),
            "the control catalog is invalid: {:?}",
            report.diagnostics
        );
        Self {
            runtime,
            held: SemanticControlState::new(),
            pressed: Vec::new(),
        }
    }

    pub fn key(&mut self, code: KeyCode, shift: bool, down: bool, repeat: bool) {
        let code = format!("{code:?}");
        // Shift only means something with a squad's number; elsewhere it is held for the mouse.
        let stroke = chord(&code, shift && code.starts_with("Digit"));
        let decisions = if down {
            self.runtime.input_down(stroke, repeat, NO_CLOCK_MS)
        } else {
            self.runtime.input_up(&stroke, NO_CLOCK_MS)
        };
        self.apply(&decisions);
    }

    /// Lets every key go, when the window loses the keyboard.
    pub fn release_all(&mut self) {
        let decision = self.runtime.reset("focusLost");
        self.apply(&[decision]);
    }

    fn apply(&mut self, decisions: &[RuntimeDecision]) {
        self.held.apply_decisions(decisions);
        for dispatch in decisions.iter().flat_map(|decision| &decision.dispatches) {
            if dispatch.phase == RuntimeActionPhase::Press && !dispatch.repeat {
                self.pressed.push(dispatch.action.clone());
            }
        }
    }

    /// The actions pressed since the last call.
    pub fn take_pressed(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pressed)
    }

    /// +1, 0 or −1 by which of the two are held.
    pub fn axis(&self, less: &str, more: &str) -> f32 {
        let held = |action| f32::from(u8::from(self.held.is_held(action)));
        held(more) - held(less)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_press_and_hold_actions() {
        let mut controls = Controls::new();
        controls.key(KeyCode::Space, true, true, false);
        controls.key(KeyCode::Space, true, true, true);
        controls.key(KeyCode::KeyD, false, true, false);
        controls.key(KeyCode::Digit3, true, true, false);
        let pressed = controls.take_pressed();
        assert_eq!(pressed[..2], [PAUSE, PAN_RIGHT]);
        assert_eq!(squad_of(FORM_SQUAD, &pressed[2]), Some(3));
        assert!((controls.axis(PAN_LEFT, PAN_RIGHT) - 1.0).abs() < f32::EPSILON);
        controls.release_all();
        assert!(controls.axis(PAN_LEFT, PAN_RIGHT).abs() < f32::EPSILON);
    }
}
