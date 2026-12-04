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
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.add(egui::TextEdit::singleline(&mut text).id(id))
                    .request_focus();
            });
        });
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

fn commit(text: &str, starts_composition: bool) -> Vec<Event> {
    let mut events = Vec::new();
    if starts_composition {
        events.push(Event::Ime(ImeEvent::Enabled));
    }
    events.push(Event::Ime(ImeEvent::Commit(text.to_string())));
    events.push(Event::Ime(ImeEvent::Disabled));
    events
}

#[test]
fn commit_is_dropped_when_no_composition_started() {
    let mut frames = letters("th");
    frames.push(commit("ư", false));
    assert_eq!(typed(frames), "th");
}

#[test]
fn commit_is_inserted_when_enabled_comes_first() {
    // `thwr` in Telex: the letters arrive as keys, then Backspace and a commit replace the vowel.
    let mut frames = letters("th");
    frames.push(commit("ư", true));
    frames.push(vec![backspace()]);
    frames.push(commit("ử", true));
    assert_eq!(typed(frames), "thử");
}
