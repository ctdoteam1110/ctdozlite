//! What `TextEdit` does with the IME events the vendored egui-winit sends on Linux when an input
//! method commits without a preedit (see vendor/egui-winit/PATCHES.md).

use eframe::egui;
use egui::{Event, ImeEvent, Key, Modifiers};

/// Types each frame's events into a focused single-line `TextEdit` and returns its text.
fn typed(frames: Vec<Vec<Event>>) -> String {
    let ctx = egui::Context::default();
    let id = egui::Id::new("field");
    let mut text = String::new();
    // The first frame only gives the field focus, so it sees the events of the next ones.
    for events in std::iter::once(Vec::new()).chain(frames) {
        let input = egui::RawInput {
            events,
            focused: true,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show_inside(ui, |ui| {
                ui.add(egui::TextEdit::singleline(&mut text).id(id))
                    .request_focus();
            });
        });
        out.textures_delta.clear();
    }
    text
}

fn letters(s: &str) -> Vec<Vec<Event>> {
    s.chars()
        .map(|c| vec![Event::Text(c.to_string())])
        .collect()
}

fn backspace() -> Event {
    Event::Key {
        key: Key::Backspace,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn commit_without_prior_composition_is_inserted() {
    let mut frames = letters("th");
    frames.push(vec![Event::Ime(ImeEvent::Commit("ư".to_string()))]);
    frames.push(vec![backspace()]);
    frames.push(vec![Event::Ime(ImeEvent::Commit("ử".to_string()))]);
    assert_eq!(typed(frames), "thử");
}
