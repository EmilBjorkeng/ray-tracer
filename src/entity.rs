use std::num::ParseIntError;
use std::str::FromStr;
use std::fmt;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EntityId(u32);

impl FromStr for EntityId {
    type Err = ParseIntError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse::<u32>().map(EntityId)
    }
}

impl fmt::Display for EntityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

static USED_IDS: Mutex<Vec<EntityId>> = Mutex::new(Vec::new());

pub fn used_ids() -> Vec<EntityId> {
    USED_IDS.lock().unwrap().clone()
}

#[derive(Default)]
pub struct EntityIdManager {
    next: u32,
}

impl EntityIdManager {
    pub fn new() -> Self {
        EntityIdManager { next: 0 }
    }

    pub fn next(&mut self) -> EntityId {
        let id = EntityId(self.next);
        self.next += 1;
        USED_IDS.lock().unwrap().push(id);
        id
    }

    #[allow(dead_code)]
    pub fn release(&mut self, id: EntityId) {
        USED_IDS.lock().unwrap().retain(|&used| used != id);
    }

    pub fn release_all_except(&mut self, keep: &[EntityId]) {
        USED_IDS.lock().unwrap().retain(|id| keep.contains(id));
    }
}