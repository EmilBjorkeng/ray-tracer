use crate::map::available_maps;
use crate::console::command::{COMMANDS, DEBUG_MODES};
use crate::entity::used_ids;

pub struct Completion {
    pub line: String,
    pub options: Vec<String>,
    pub hint: Option<&'static str>,
}

pub fn complete(line: &str) -> Completion {
    let start = line.rfind(' ').map_or(0, |i| i + 1);
    let (before, partial) = line.split_at(start);
    let previous: Vec<&str> = before.split_whitespace().collect();

    let mut matches = candidates(&previous);
    matches.retain(|word| word.starts_with(partial));

    match matches.as_slice() {
        [] => Completion {
            line: line.to_string(),
            options: Vec::new(),
            hint: hint(&previous),
        },
        [only] => Completion {
            line: format!("{before}{only} "),
            options: Vec::new(),
            hint: None,
        },
        many => Completion {
            line: format!("{before}{}", common_prefix(many)),
            options: matches,
            hint: hint(&previous),
        },
    }
}

fn candidates(previous: &[&str]) -> Vec<String> {
    match previous {
        [] => to_strings(COMMANDS),
        ["map"] => available_maps(),
        ["debug"] => to_strings(DEBUG_MODES),
        ["tp" | "tpr" | "kill"] => used_ids().iter().map(|id| id.to_string()).collect(),
        _ => Vec::new(),
    }
}

fn hint(previous: &[&str]) -> Option<&'static str> {
    match previous {
        ["map"] => Some("<map>"),
        ["debug"] => Some("[mode]"),
        ["tp" | "tpr"] => Some("[id]"),
        ["kill"] => Some("<id>"),
        _ => None,
    }
}

fn to_strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

fn common_prefix(words: &[String]) -> &str {
    let mut prefix = words[0].as_str();
    for word in &words[1..] {
        while !word.starts_with(prefix) {
            let end = prefix.char_indices().next_back().map_or(0, |(i, _)| i);
            prefix = &prefix[..end];
        }
    }
    prefix
}