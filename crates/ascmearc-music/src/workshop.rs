//! Threads that make the networks' breaths of the streams given to them
//! ([`MusicStream::sung_with`](crate::MusicStream::sung_with)), the one that is needed soonest first,
//! whosever stream it is.
//!
//! - **The same bits** whatever their number and the order in which they are done: each breath carries
//!   all that it is made from, and one thread at a time has it.
//! - **Only off the audio thread**: where a stream's sound is not there yet, its thread makes it if
//!   nobody has begun on it, or waits for it.
//! - **Shared**: a workshop is a handle. Its threads end with the last one, whose drop waits for them.
//!   One whose threads cannot be started has none, and its streams make their breaths themselves.

use core::fmt;
use std::boxed::Box;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use std::vec::Vec;

use crate::making::{Hands, Making};

/// Pieces of work before a breath goes back with its sound: some tenths of a second of it.
const BATCH: usize = 10;

/// A breath to work on.
struct Order {
    /// When its sound is missed, in microseconds since the workshop began.
    due: i64,
    /// Whose it is: the client's number, and the breath's with it.
    client: u64,
    serial: u64,
    making: Box<Making>,
    home: Sender<(u64, Box<Making>)>,
}

/// What lies there to be done, and whether the workshop has closed.
#[derive(Default)]
struct Bench {
    orders: Vec<Order>,
    clients: u64,
    closed: bool,
}

#[derive(Default)]
struct Room {
    bench: Mutex<Bench>,
    /// Told of each order, and of the end.
    news: Condvar,
}

impl Room {
    fn bench(&self) -> MutexGuard<'_, Bench> {
        self.bench.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The order that is due first, once there is one; `None` at the end.
    fn next(&self) -> Option<Order> {
        let mut bench = self.bench();
        loop {
            if bench.closed {
                return None;
            }
            let first = (0..bench.orders.len()).min_by_key(|k| bench.orders[*k].due);
            if let Some(k) = first {
                return Some(bench.orders.swap_remove(k));
            }
            bench = (self.news.wait(bench)).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// A thread's life.
    fn work(&self) {
        while let Some(mut order) = self.next() {
            for _ in 0..BATCH {
                order.making.go_on();
            }
            // Its stream may be gone.
            let _ = order.home.send((order.serial, order.making));
        }
    }
}

struct Threads {
    room: Arc<Room>,
    /// The time of the first order: a page has no clock.
    began: OnceLock<Instant>,
    all: Vec<JoinHandle<()>>,
}

impl Drop for Threads {
    fn drop(&mut self) {
        self.room.bench().closed = true;
        self.room.news.notify_all();
        for thread in self.all.drain(..) {
            let _ = thread.join();
        }
    }
}

/// See the module's documentation.
#[derive(Clone)]
pub struct Workshop(Arc<Threads>);

impl fmt::Debug for Workshop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Workshop").field(&self.threads()).finish()
    }
}

impl Workshop {
    /// One of so many threads, as many as the system starts, each calling `start` first: to take the
    /// priority of the thread that renders, which waits for the work that one of these has in hand.
    #[must_use]
    pub fn new(threads: usize, start: fn()) -> Self {
        let room = Arc::new(Room::default());
        let thread = |k| {
            let room = Arc::clone(&room);
            let life = move || {
                start();
                room.work();
            };
            let named = std::thread::Builder::new().name(std::format!("breath-{k}"));
            named.spawn(life).ok()
        };
        let all = (1..=threads).map_while(thread).collect();
        let began = OnceLock::new();
        Self(Arc::new(Threads { room, began, all }))
    }

    /// How many threads it has.
    #[must_use]
    pub fn threads(&self) -> usize {
        self.0.all.len()
    }

    /// The hands of one stream; `None` where there is no thread.
    pub(crate) fn hands(&self) -> Option<Box<dyn Hands>> {
        if self.threads() == 0 {
            return None;
        }
        let mut bench = self.0.room.bench();
        bench.clients += 1;
        let (home, back) = channel();
        Some(Box::new(Client {
            shop: self.clone(),
            number: bench.clients,
            home,
            back,
        }))
    }
}

/// A stream at the workshop.
#[derive(Debug)]
struct Client {
    shop: Workshop,
    number: u64,
    home: Sender<(u64, Box<Making>)>,
    back: Receiver<(u64, Box<Making>)>,
}

/// A stream that is gone needs nothing any more.
impl Drop for Client {
    fn drop(&mut self) {
        let orders = &mut self.shop.0.room.bench().orders;
        orders.retain(|order| order.client != self.number);
    }
}

impl Hands for Client {
    fn give(&mut self, serial: u64, spare: i64, making: Box<Making>) {
        let shop = &self.shop.0;
        let order = Order {
            due: shop.began.get_or_init(Instant::now).elapsed().as_micros() as i64 + spare,
            client: self.number,
            serial,
            making,
            home: self.home.clone(),
        };
        shop.room.bench().orders.push(order);
        shop.room.news.notify_one();
    }

    fn recall(&mut self, serial: u64) -> Option<Box<Making>> {
        let orders = &mut self.shop.0.room.bench().orders;
        let own = |order: &Order| (order.client, order.serial) == (self.number, serial);
        let k = orders.iter().position(own)?;
        Some(orders.swap_remove(k).making)
    }

    fn back(&mut self, wait: Duration) -> Option<(u64, Box<Making>)> {
        self.back.recv_timeout(wait).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chorus::tests::someone_making;

    /// Who is missed first comes first, whoever gave it and when.
    #[test]
    fn the_breath_that_is_needed_soonest_comes_first() {
        let threads = Threads {
            room: Arc::default(),
            began: OnceLock::new(),
            all: Vec::new(),
        };
        let room = Arc::clone(&threads.room);
        let shop = Workshop(Arc::new(threads));
        let client = |number| {
            let (home, back) = channel();
            let shop = shop.clone();
            Client {
                shop,
                number,
                home,
                back,
            }
        };
        let (mut one, mut other) = (client(1), client(2));
        one.give(1, 4_000_000, someone_making());
        one.give(2, 2_000_000, someone_making());
        other.give(1, 1_000_000, someone_making());
        other.give(2, 3_000_000, someone_making());
        // One that its stream cannot wait for is its stream's again.
        assert!(one.recall(2).is_some());
        assert!(one.recall(2).is_none());
        let order = || room.next().map(|order| (order.client, order.serial));
        assert_eq!(
            [order(), order(), order()],
            [(2, 1), (2, 2), (1, 1)].map(Some)
        );
    }

    /// Its threads do the work, and what is left for a stream that is gone is not done.
    #[test]
    fn a_breath_comes_back_further_on() {
        let shop = Workshop::new(1, || {});
        let mut client = shop.hands().expect("a thread");
        let mut making = someone_making();
        for serial in 1..1000 {
            client.give(serial, 0, making);
            let back = client.back(Duration::MAX).expect("it comes back");
            assert_eq!(back.0, serial);
            making = back.1;
        }
        assert!(making.done() && !making.sound.is_empty());
        let idle = Workshop(Arc::new(Threads {
            room: Arc::default(),
            began: OnceLock::new(),
            all: Vec::new(),
        }));
        let (home, back) = channel();
        let mut gone = Client {
            shop: idle.clone(),
            number: 1,
            home,
            back,
        };
        gone.give(1, 0, someone_making());
        drop(gone);
        assert!(idle.0.room.bench().orders.is_empty());
    }
}
