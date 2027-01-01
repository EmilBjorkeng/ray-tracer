use std::collections::HashMap;
use minifb::Key;

use crate::console::command::Command;

#[derive(Default)]
pub struct Bindings {
    current: HashMap<Key, String>,
}

impl Bindings {
    pub fn new(defaults: Vec<Command>) -> Self {
        let mut bindings = Self::default();
        bindings.apply(defaults);
        bindings
    }

    pub fn apply(&mut self, commands: Vec<Command>) {
        for command in commands {
            match command {
                Command::Bind { key, command } => self.bind(key, command),
                Command::Unbind { key } => { self.unbind(key); },
                _ => {}
            }
        }
    }

    pub fn list(&self) -> Vec<(&'static str, &str)> {
        KEY_NAMES
            .iter()
            .filter_map(|(key, name)| Some((*name, self.current.get(key)?.as_str())))
            .collect()
    }

    pub fn bind(&mut self, key: Key, command: String) {
        self.current.insert(key, command);
    }

    pub fn unbind(&mut self, key: Key) -> bool {
        self.current.remove(&key).is_some()
    }

    pub fn pressed(&self, keys: &[Key]) -> Vec<&str> {
        keys.iter()
            .filter_map(|key| self.current.get(key).map(String::as_str))
            .collect()
    }
}

#[rustfmt::skip]
const KEY_NAMES: &[(Key, &str)] = &[
    // Letters
    (Key::A, "a"), (Key::B, "b"), (Key::C, "c"), (Key::D, "d"), (Key::E, "e"),
    (Key::F, "f"), (Key::G, "g"), (Key::H, "h"), (Key::I, "i"), (Key::J, "j"),
    (Key::K, "k"), (Key::L, "l"), (Key::M, "m"), (Key::N, "n"), (Key::O, "o"),
    (Key::P, "p"), (Key::Q, "q"), (Key::R, "r"), (Key::S, "s"), (Key::T, "t"),
    (Key::U, "u"), (Key::V, "v"), (Key::W, "w"), (Key::X, "x"), (Key::Y, "y"),
    (Key::Z, "z"),
    // Numbers
    (Key::Key0, "0"), (Key::Key1, "1"), (Key::Key2, "2"), (Key::Key3, "3"),
    (Key::Key4, "4"), (Key::Key5, "5"), (Key::Key6, "6"), (Key::Key7, "7"),
    (Key::Key8, "8"), (Key::Key9, "9"),
    // Function keys
    (Key::F1, "f1"), (Key::F2, "f2"), (Key::F3, "f3"), (Key::F4, "f4"),
    (Key::F5, "f5"), (Key::F6, "f6"), (Key::F7, "f7"), (Key::F8, "f8"),
    (Key::F9, "f9"), (Key::F10, "f10"), (Key::F11, "f11"), (Key::F12, "f12"),
    // Arrows
    (Key::Up, "up"), (Key::Down, "down"), (Key::Left, "left"), (Key::Right, "right"),
    // Special keys
    (Key::Space, "space"), (Key::Enter, "enter"), (Key::Tab, "tab"),
    (Key::Backspace, "backspace"), (Key::Insert, "insert"), (Key::Delete, "delete"),
    (Key::Home, "home"), (Key::End, "end"),
    (Key::PageUp, "pageup"), (Key::PageDown, "pagedown"),
    (Key::LeftShift, "lshift"), (Key::RightShift, "rshift"),
    (Key::LeftCtrl, "lctrl"), (Key::RightCtrl, "rctrl"),
    (Key::LeftAlt, "lalt"), (Key::RightAlt, "ralt"),
];

pub fn key_name(key: Key) -> Option<&'static str> {
    KEY_NAMES.iter().find(|(k, _)| *k == key).map(|(_, name)| *name)
}

pub fn key_from_name(name: &str) -> Option<Key> {
    KEY_NAMES
        .iter()
        .find(|(_, n)| n.eq_ignore_ascii_case(name))
        .map(|(key, _)| *key)
}