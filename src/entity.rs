#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EntityId(u32);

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
        id
    }
}
