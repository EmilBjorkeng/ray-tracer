use std::cell::RefCell;
use std::rc::Rc;

use minifb::{InputCallback, Window};

pub struct TypedChars(Rc<RefCell<String>>);

struct CharCallback(Rc<RefCell<String>>);

impl InputCallback for CharCallback {
    fn add_char(&mut self, uni_char: u32) {
        if let Some(c) = char::from_u32(uni_char) {
            self.0.borrow_mut().push(c);
        }
    }
}

impl TypedChars {
    pub fn attach(window: &mut Window) -> Self {
        let buffer = Rc::new(RefCell::new(String::new()));
        window.set_input_callback(Box::new(CharCallback(buffer.clone())));
        Self(buffer)
    }

    pub fn take(&self) -> String {
        std::mem::take(&mut *self.0.borrow_mut())
    }
}

#[derive(Default)]
pub struct TextInput {
    text: String,
    cursor: usize,
}

impl TextInput {
    pub fn insert(&mut self, c: char) {
        if !c.is_control() {
            self.text.insert(self.cursor, c);
            self.cursor += c.len_utf8();
        }
    }

    pub fn left(&mut self) {
        if let Some(c) = self.text[..self.cursor].chars().next_back() {
            self.cursor -= c.len_utf8();
        }
    }

    pub fn right(&mut self) {
        if let Some(c) = self.text[self.cursor..].chars().next() {
            self.cursor += c.len_utf8();
        }
    }

    pub fn home(&mut self) {
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.cursor = self.text.len();
    }

    pub fn backspace(&mut self) {
        if self.cursor > 0 {
            self.left();
            self.text.remove(self.cursor);
        }
    }

    pub fn delete(&mut self) {
        if self.cursor < self.text.len() {
            self.text.remove(self.cursor);
        }
    }

    pub fn set(&mut self, text: String) {
        self.cursor = text.len();
        self.text = text;
    }

    pub fn take(&mut self) -> String {
        self.cursor = 0;
        std::mem::take(&mut self.text)
    }

    pub fn visible(&self, max_chars: usize) -> (String, usize) {
        let column = self.text[..self.cursor].chars().count();
        let start = column.saturating_sub(max_chars.saturating_sub(1));
        let text = self.text.chars().skip(start).take(max_chars).collect();
        (text, column - start)
    }

    pub fn before_cursor(&self) -> &str {
        &self.text[..self.cursor]
    }
}