//! Images prepared on a few threads while the output that shows them is composed.

use std::sync::mpsc::{self, Receiver};
use std::sync::{Mutex, PoisonError};

use super::source::MAX_CONCURRENT_DECODES;

/// The results of [`prepare_ahead`] in the order of their items: taking one waits for it.
pub(crate) struct PreparedAhead<P>(std::vec::IntoIter<Receiver<P>>);

impl<P> Iterator for PreparedAhead<P> {
    type Item = P;

    fn next(&mut self) -> Option<P> {
        let prepared = self.0.next()?;
        Some(
            prepared
                .recv()
                .expect("an image should be prepared without a panic"),
        )
    }
}

/// Runs `prepare` on every item, as many at once as images are decoded together, while `compose`
/// takes the results in order.
///
/// When `compose` ends before it took them all, the items not started yet are left out.
pub(crate) fn prepare_ahead<I: Sync, P: Send, T>(
    items: &[I],
    prepare: impl Fn(&I) -> P + Sync,
    compose: impl FnOnce(PreparedAhead<P>) -> T,
) -> T {
    let (tasks, prepared): (Vec<_>, Vec<_>) = items
        .iter()
        .map(|item| {
            let (done, prepared) = mpsc::channel();
            ((item, done), prepared)
        })
        .unzip();
    let tasks = Mutex::new(tasks.into_iter());
    let next_task = || tasks.lock().unwrap_or_else(PoisonError::into_inner).next();
    let work = || {
        while let Some((item, done)) = next_task() {
            // Nobody takes the results any more once `compose` ended.
            if done.send(prepare(item)).is_err() {
                break;
            }
        }
    };

    std::thread::scope(|scope| {
        for _ in 0..MAX_CONCURRENT_DECODES.min(items.len()) {
            scope.spawn(work);
        }
        compose(PreparedAhead(prepared.into_iter()))
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::{MAX_CONCURRENT_DECODES, prepare_ahead};

    #[test]
    fn results_keep_the_order_of_the_items() {
        let items: Vec<u64> = (0..12).collect();

        let doubled: Vec<_> = prepare_ahead(
            &items,
            |item| {
                // The first items take the longest.
                std::thread::sleep(Duration::from_millis(12 - item));
                item * 2
            },
            |prepared| prepared.collect(),
        );

        assert_eq!(doubled, (0..12).map(|item| item * 2).collect::<Vec<_>>());
    }

    #[test]
    fn several_items_are_prepared_at_the_same_time() {
        // Every item waits until as many as the threads are being prepared.
        let together = Barrier::new(MAX_CONCURRENT_DECODES);

        let prepared = prepare_ahead(
            &[(); MAX_CONCURRENT_DECODES],
            |()| together.wait(),
            |prepared| prepared.count(),
        );

        assert_eq!(prepared, MAX_CONCURRENT_DECODES);
    }

    #[test]
    fn items_not_started_are_left_out_when_composing_ends_early() {
        let started = AtomicUsize::new(0);

        let first = prepare_ahead(
            &[(); 100],
            |()| {
                started.fetch_add(1, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(5));
            },
            |mut prepared| prepared.next(),
        );

        assert_eq!(first, Some(()));
        assert!(started.into_inner() < 100);
    }

    #[test]
    fn nothing_to_prepare_gives_no_results() {
        assert_eq!(prepare_ahead(&[], |()| (), |prepared| prepared.count()), 0);
    }
}
