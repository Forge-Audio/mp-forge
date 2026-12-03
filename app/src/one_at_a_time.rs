//! Letting one thing of a kind be under way at a time, such as one install or one sign-in, and stopping it.

use std::sync::{Mutex, MutexGuard};

use workbench_engine::stop_signal::StopSignal;

/// What is under way of one kind, with the signal that stops it. Nothing, when nothing is.
pub type UnderWay = Mutex<Option<StopSignal>>;

/// One piece of work, for as long as this is held. Nothing else of its kind starts meanwhile.
pub struct Turn<'a> {
    of: &'a UnderWay,
    pub stop: StopSignal,
}

impl<'a> Turn<'a> {
    /// Says `why_not` when something of this kind is under way already.
    pub fn claim(of: &'a UnderWay, why_not: &str) -> Result<Self, String> {
        let mut under_way = held(of);
        if under_way.is_some() {
            return Err(why_not.to_string());
        }
        let stop = StopSignal::default();
        *under_way = Some(stop.clone());
        Ok(Self { of, stop })
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *held(self.of) = None;
    }
}

fn held(under_way: &UnderWay) -> MutexGuard<'_, Option<StopSignal>> {
    under_way.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Asks what is under way to stop. Does nothing when nothing is.
pub fn stop(under_way: &UnderWay) {
    held(under_way).iter().for_each(StopSignal::ask_to_stop);
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALREADY_UNDER_WAY: &str = "That is already under way.";

    #[test]
    fn only_one_of_a_kind_is_under_way_at_a_time_and_the_next_may_start_once_it_ends() {
        let installing = UnderWay::default();
        let first = Turn::claim(&installing, ALREADY_UNDER_WAY).unwrap();

        assert!(Turn::claim(&installing, ALREADY_UNDER_WAY).is_err_and(|why| why == ALREADY_UNDER_WAY));
        drop(first);

        assert!(Turn::claim(&installing, ALREADY_UNDER_WAY).is_ok());
    }

    #[test]
    fn what_is_under_way_hears_that_it_is_to_stop_and_stopping_nothing_does_nothing() {
        let signing_in = UnderWay::default();
        stop(&signing_in);
        let turn = Turn::claim(&signing_in, ALREADY_UNDER_WAY).unwrap();

        assert!(!turn.stop.is_asked());
        stop(&signing_in);

        assert!(turn.stop.is_asked());
    }
}
