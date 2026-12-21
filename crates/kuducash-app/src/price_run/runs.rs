//! The runs in flight: at most `max` at a time per slot, granted in arrival order, and
//! cancellable by id, by owner or by book (DOM-PRICE-PROVIDER 4.4, amendment 5).

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use kuducash_domain::ids::BookId;
use uuid::Uuid;

use crate::AppError;
use crate::price_run::ports::RunCancel;

/// A run's id, chosen by the client and unique within its owner (FEAT-PRICE-PROVIDERS 7.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunId(pub Uuid);

/// The registry of runs. One per process, in `PriceEnv`.
pub struct PriceRuns {
    shared: Arc<Shared>,
}

struct Shared {
    max: usize,
    state: Mutex<State>,
    /// Signalled whenever a slot frees up, a run is queued or a run is cancelled.
    changed: Condvar,
}

#[derive(Default)]
struct State {
    next_ticket: u64,
    slots: HashMap<String, Slot>,
    owners: HashMap<String, HashMap<RunId, RunCancel>>,
    books: HashMap<BookId, HashSet<(String, RunId)>>,
    /// Cancels that arrived before their run did (the UI sends `cancel_price_run` as a
    /// separate request): the last `EARLY_CANCELS` ids per owner.
    early_cancels: HashMap<String, VecDeque<RunId>>,
}

/// How many cancels for not-yet-started runs are remembered per owner.
const EARLY_CANCELS: usize = 64;

#[derive(Default)]
struct Slot {
    /// The tickets of waiting runs, oldest first.
    queue: VecDeque<u64>,
    live: usize,
}

/// A run that holds a slot. Dropping it frees the slot and forgets the run.
pub struct RunGuard {
    shared: Arc<Shared>,
    owner: String,
    slot: String,
    book: BookId,
    id: RunId,
    cancel: RunCancel,
}

impl fmt::Debug for RunGuard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RunGuard")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl RunGuard {
    #[must_use]
    pub fn cancel(&self) -> &RunCancel {
        &self.cancel
    }
}

fn lock(m: &Mutex<State>) -> MutexGuard<'_, State> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl State {
    /// Forgets a run that ended or was cancelled while waiting.
    fn unregister(&mut self, owner: &str, book: BookId, id: RunId) {
        if let Some(runs) = self.owners.get_mut(owner) {
            runs.remove(&id);
            if runs.is_empty() {
                self.owners.remove(owner);
            }
        }
        if let Some(runs) = self.books.get_mut(&book) {
            runs.remove(&(owner.to_owned(), id));
            if runs.is_empty() {
                self.books.remove(&book);
            }
        }
    }

    fn drop_idle_slot(&mut self, slot: &str) {
        if self
            .slots
            .get(slot)
            .is_some_and(|s| s.live == 0 && s.queue.is_empty())
        {
            self.slots.remove(slot);
        }
    }
}

impl PriceRuns {
    #[must_use]
    pub fn new(max: usize) -> PriceRuns {
        PriceRuns {
            shared: Arc::new(Shared {
                max,
                state: Mutex::new(State::default()),
                changed: Condvar::new(),
            }),
        }
    }

    /// Registers `run_id` for `owner`, then waits in FIFO order for one of `max` slots of `slot`.
    /// Err(AppError::RunCancelled) if cancelled while waiting; Err(AppError::DuplicateRun) if the id is live.
    pub fn start(
        &self,
        owner: &str,
        slot: &str,
        book: BookId,
        id: RunId,
    ) -> Result<RunGuard, AppError> {
        let shared = &self.shared;
        let mut state = lock(&shared.state);
        // A cancel that overtook its run: the run never takes a slot or runs.
        if let Some(early) = state.early_cancels.get_mut(owner)
            && let Some(pos) = early.iter().position(|e| *e == id)
        {
            early.remove(pos);
            if early.is_empty() {
                state.early_cancels.remove(owner);
            }
            return Err(AppError::RunCancelled);
        }
        let runs = state.owners.entry(owner.to_owned()).or_default();
        if runs.contains_key(&id) {
            return Err(AppError::DuplicateRun);
        }
        let cancel = RunCancel::new();
        runs.insert(id, cancel.clone());
        state
            .books
            .entry(book)
            .or_default()
            .insert((owner.to_owned(), id));
        let ticket = state.next_ticket;
        state.next_ticket += 1;
        state
            .slots
            .entry(slot.to_owned())
            .or_default()
            .queue
            .push_back(ticket);
        shared.changed.notify_all();
        loop {
            // A cancelled waiter leaves the queue without ever taking a slot (Review
            // Focus 5); the run behind it may now be at the head.
            if cancel.is_cancelled() {
                if let Some(s) = state.slots.get_mut(slot) {
                    s.queue.retain(|t| *t != ticket);
                }
                state.drop_idle_slot(slot);
                state.unregister(owner, book, id);
                shared.changed.notify_all();
                return Err(AppError::RunCancelled);
            }
            let s = state
                .slots
                .get_mut(slot)
                .expect("a waiting run's slot exists");
            if s.queue.front() == Some(&ticket) && s.live < shared.max {
                s.queue.pop_front();
                s.live += 1;
                // The next in line may fit too.
                shared.changed.notify_all();
                return Ok(RunGuard {
                    shared: shared.clone(),
                    owner: owner.to_owned(),
                    slot: slot.to_owned(),
                    book,
                    id,
                    cancel,
                });
            }
            state = shared
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Cancels a run. An id not known yet is remembered (bounded, per owner), so a
    /// `start` that arrives after its cancel is refused; a finished run's cancel
    /// is remembered the same way and is harmless.
    pub fn cancel(&self, owner: &str, id: RunId) {
        let mut state = lock(&self.shared.state);
        if let Some(cancel) = state.owners.get(owner).and_then(|runs| runs.get(&id)) {
            cancel.cancel();
        } else {
            let early = state.early_cancels.entry(owner.to_owned()).or_default();
            if !early.contains(&id) {
                if early.len() == EARLY_CANCELS {
                    early.pop_front();
                }
                early.push_back(id);
            }
        }
        self.shared.changed.notify_all();
    }

    /// Cancels every run of `owner` (a web session ending, a desktop window closing).
    pub fn cancel_owner(&self, owner: &str) {
        let mut state = lock(&self.shared.state);
        state.early_cancels.remove(owner);
        for cancel in state
            .owners
            .get(owner)
            .into_iter()
            .flat_map(HashMap::values)
        {
            cancel.cancel();
        }
        self.shared.changed.notify_all();
    }

    /// Cancels every run on `book`, running or waiting (the book closed or locked).
    pub fn cancel_book(&self, book: BookId) {
        let state = lock(&self.shared.state);
        for (owner, id) in state.books.get(&book).into_iter().flatten() {
            if let Some(cancel) = state.owners.get(owner).and_then(|runs| runs.get(id)) {
                cancel.cancel();
            }
        }
        self.shared.changed.notify_all();
    }

    /// The runs holding a slot and the runs waiting for one, for tests that must wait
    /// until a run is queued.
    #[cfg(any(test, feature = "test-support"))]
    #[must_use]
    pub fn counts(&self, slot: &str) -> (usize, usize) {
        lock(&self.shared.state)
            .slots
            .get(slot)
            .map_or((0, 0), |s| (s.live, s.queue.len()))
    }
}

impl Drop for RunGuard {
    fn drop(&mut self) {
        let mut state = lock(&self.shared.state);
        if let Some(s) = state.slots.get_mut(&self.slot) {
            s.live = s.live.saturating_sub(1);
        }
        state.drop_idle_slot(&self.slot);
        state.unregister(&self.owner, self.book, self.id);
        self.shared.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    fn book(n: u128) -> BookId {
        BookId::from_uuid(Uuid::from_u128(n))
    }

    fn id(n: u128) -> RunId {
        RunId(Uuid::from_u128(n))
    }

    /// Waits until the slot's counts satisfy `pred`. Only the outcome is asserted, never
    /// how long it took.
    fn wait_for(runs: &PriceRuns, slot: &str, pred: impl Fn(usize, usize) -> bool) {
        while !{
            let (live, waiting) = runs.counts(slot);
            pred(live, waiting)
        } {
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn runs_at_most_four_per_slot_fifo() {
        let runs = Arc::new(PriceRuns::new(4));
        let held = Arc::new(AtomicUsize::new(0));
        let max_held = Arc::new(AtomicUsize::new(0));
        let order = Arc::new(Mutex::new(Vec::new()));
        let mut releases = Vec::new();
        let mut threads = Vec::new();
        for n in 0..6_usize {
            let (tx, rx) = mpsc::channel::<()>();
            releases.push(tx);
            let (runs2, held2, max2, order2) =
                (runs.clone(), held.clone(), max_held.clone(), order.clone());
            threads.push(thread::spawn(move || {
                let guard = runs2.start("tab", "s", book(1), id(n as u128)).unwrap();
                let now = held2.fetch_add(1, Ordering::SeqCst) + 1;
                max2.fetch_max(now, Ordering::SeqCst);
                order2.lock().unwrap().push(n);
                rx.recv().unwrap();
                held2.fetch_sub(1, Ordering::SeqCst);
                drop(guard);
            }));
            // Arrival order is the spawn order: each run is registered before the next.
            if n < 4 {
                while order.lock().unwrap().len() < n + 1 {
                    thread::sleep(Duration::from_millis(1));
                }
            } else {
                wait_for(&runs, "s", |_, waiting| waiting == n - 3);
            }
        }
        assert_eq!(runs.counts("s"), (4, 2));
        for (n, release) in releases.iter().enumerate() {
            release.send(()).unwrap();
            let expected = (n + 5).min(6);
            while order.lock().unwrap().len() < expected {
                thread::sleep(Duration::from_millis(1));
            }
        }
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(*order.lock().unwrap(), vec![0, 1, 2, 3, 4, 5]);
        assert!(max_held.load(Ordering::SeqCst) <= 4);
        assert_eq!(runs.counts("s"), (0, 0));
    }

    #[test]
    fn cancel_while_waiting_never_takes_a_slot() {
        let runs = Arc::new(PriceRuns::new(4));
        let mut guards: Vec<_> = (0..4)
            .map(|n| runs.start("tab", "s", book(1), id(n)).unwrap())
            .collect();
        let fifth = {
            let runs = runs.clone();
            thread::spawn(move || runs.start("tab", "s", book(1), id(5)).map(|_| ()))
        };
        wait_for(&runs, "s", |_, waiting| waiting == 1);
        let sixth = {
            let runs = runs.clone();
            thread::spawn(move || runs.start("tab", "s", book(1), id(6)).map(|g| g.id))
        };
        wait_for(&runs, "s", |_, waiting| waiting == 2);

        runs.cancel("tab", id(5));
        assert!(matches!(fifth.join().unwrap(), Err(AppError::RunCancelled)));
        assert_eq!(runs.counts("s"), (4, 1));

        guards.pop();
        assert_eq!(sixth.join().unwrap().unwrap(), id(6));
        drop(guards);
        assert_eq!(runs.counts("s"), (0, 0));
    }

    #[test]
    fn duplicate_live_id_rejected() {
        let runs = PriceRuns::new(4);
        let guard = runs.start("tab", "s", book(1), id(1)).unwrap();
        assert!(matches!(
            runs.start("tab", "s", book(1), id(1)),
            Err(AppError::DuplicateRun)
        ));
        // Another owner may use the same id.
        let other = runs.start("other", "s", book(1), id(1)).unwrap();
        drop((guard, other));
        assert!(runs.start("tab", "s", book(1), id(1)).is_ok());
    }

    #[test]
    fn cancel_book_cancels_running_and_waiting() {
        let runs = Arc::new(PriceRuns::new(4));
        let guards: Vec<_> = (0..4)
            .map(|n| runs.start("tab", "s", book(1), id(n)).unwrap())
            .collect();
        let other_book = runs.start("tab", "t", book(2), id(10)).unwrap();
        let waiting = {
            let runs = runs.clone();
            thread::spawn(move || runs.start("tab", "s", book(1), id(5)).map(|_| ()))
        };
        wait_for(&runs, "s", |_, w| w == 1);

        runs.cancel_book(book(1));
        assert!(matches!(
            waiting.join().unwrap(),
            Err(AppError::RunCancelled)
        ));
        assert!(guards.iter().all(|g| g.cancel().is_cancelled()));
        assert!(!other_book.cancel().is_cancelled());
        assert_eq!(runs.counts("s"), (4, 0));
    }

    #[test]
    fn cancel_owner_cancels_only_its_runs() {
        let runs = PriceRuns::new(4);
        let mine = runs.start("a", "s", book(1), id(1)).unwrap();
        let theirs = runs.start("b", "s", book(1), id(2)).unwrap();
        runs.cancel_owner("a");
        assert!(mine.cancel().is_cancelled());
        assert!(!theirs.cancel().is_cancelled());
        // Unknown owners and ids are ignored.
        runs.cancel_owner("nobody");
        runs.cancel("b", id(99));
        assert!(!theirs.cancel().is_cancelled());
    }

    #[test]
    fn cancel_before_start_refuses_that_run_once() {
        let runs = PriceRuns::new(1);
        runs.cancel("tab", id(1));
        // Takes no slot and doesn't run.
        assert!(matches!(
            runs.start("tab", "s", book(1), id(1)),
            Err(AppError::RunCancelled)
        ));
        assert_eq!(runs.counts("s"), (0, 0));
        // Remembered once: the id can be used again, and other owners/ids are unaffected.
        runs.cancel("tab", id(2));
        assert!(runs.start("other", "s", book(1), id(2)).is_ok());
        assert!(runs.start("tab", "s", book(1), id(1)).is_ok());
    }

    #[test]
    fn early_cancels_are_bounded_and_cleared_by_cancel_owner() {
        let runs = PriceRuns::new(100);
        for n in 0..=64_u128 {
            runs.cancel("tab", id(n));
        }
        // The oldest of 65 was dropped; the newest 64 are remembered.
        assert!(runs.start("tab", "s", book(1), id(0)).is_ok());
        assert!(matches!(
            runs.start("tab", "s", book(1), id(64)),
            Err(AppError::RunCancelled)
        ));
        runs.cancel("tab", id(70));
        runs.cancel_owner("tab");
        assert!(runs.start("tab", "s", book(1), id(70)).is_ok());
    }
}
