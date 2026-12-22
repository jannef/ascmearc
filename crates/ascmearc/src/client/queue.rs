//! The client's queues: what one step of a frame asks of a later one.

/// What was asked this frame, in the order it was asked. `Client::frame` empties its queues as
/// the frame begins, so whatever reads one reads this frame's and nothing older; several steps
/// may read the same queue.
#[derive(Debug)]
pub struct Queue<T: Send + Sync + 'static>(Vec<T>);

impl<T: Send + Sync + 'static> Default for Queue<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T: Send + Sync + 'static> Queue<T> {
    /// Asks for `item`, behind what was asked before.
    pub fn write(&mut self, item: T) {
        self.0.push(item);
    }

    /// What was asked this frame, oldest first.
    pub fn read(&self) -> std::slice::Iter<'_, T> {
        self.0.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Takes back what was asked after the first `len`.
    pub fn truncate(&mut self, len: usize) {
        self.0.truncate(len);
    }

    /// A new frame: nothing is asked yet.
    pub fn clear(&mut self) {
        self.0.clear();
    }
}
