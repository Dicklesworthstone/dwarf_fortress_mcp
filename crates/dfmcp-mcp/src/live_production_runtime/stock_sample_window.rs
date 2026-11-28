//! Eligible tick range for the next stock sample on a still-achievable original watch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SampleWindow {
    pub(crate) earliest: u64,
    pub(crate) latest: u64,
}

impl SampleWindow {
    pub(crate) fn remaining(
        current: u64,
        counted_from: u64,
        cadence: u64,
        remaining: u32,
        deadline: u64,
    ) -> Option<Self> {
        // A paused census can contribute at most once, however far time advances.
        let after_next = remaining.checked_sub(1)?;
        let latest = deadline.checked_sub(cadence.checked_mul(u64::from(after_next))?)?;
        let earliest = counted_from.checked_add(cadence)?;
        (cadence > 0 && counted_from <= current && current < earliest && earliest <= latest)
            .then_some(Self { earliest, latest })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_offered_interval_preserves_a_complete_sample_schedule() {
        // Independent oracle: simulate one census at the end of the chosen interval,
        // then poll every following tick. Short advances before eligibility are allowed.
        for cadence in 1..=5 {
            for current in 0..cadence {
                for remaining in 1..=4 {
                    for deadline in current..=23 {
                        let window =
                            SampleWindow::remaining(current, 0, cadence, remaining, deadline);
                        for end in current + 1..=deadline {
                            let mut samples = 0;
                            let mut counted = 0;
                            for tick in end..=deadline {
                                if tick - counted >= cadence {
                                    counted = tick;
                                    samples += 1;
                                }
                            }
                            assert_eq!(
                                window.is_some_and(|w| end <= w.latest),
                                samples >= remaining,
                                "cadence={cadence} start={current} end={end} remaining={remaining} deadline={deadline}",
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn partial_cadence_deadline_equality_and_unrepresentable_times() {
        assert_eq!(
            SampleWindow::remaining(105, 100, 10, 3, 130),
            Some(SampleWindow {
                earliest: 110,
                latest: 110
            })
        );
        assert_eq!(SampleWindow::remaining(105, 100, 10, 3, 129), None);
        assert_eq!(
            SampleWindow::remaining(105, 100, 10, 1, 132),
            Some(SampleWindow {
                earliest: 110,
                latest: 132
            })
        );
        assert_eq!(
            SampleWindow::remaining(u64::MAX - 1, u64::MAX - 1, 1, 1, u64::MAX),
            Some(SampleWindow {
                earliest: u64::MAX,
                latest: u64::MAX
            })
        );
        assert_eq!(
            SampleWindow::remaining(u64::MAX, u64::MAX, 1, 1, u64::MAX),
            None
        );
        assert_eq!(SampleWindow::remaining(0, 0, u64::MAX, 3, u64::MAX), None);
        assert_eq!(SampleWindow::remaining(100, 101, 10, 1, 120), None);
        assert_eq!(SampleWindow::remaining(110, 100, 10, 1, 120), None);
        assert_eq!(SampleWindow::remaining(100, 100, 0, 1, 120), None);
        assert_eq!(SampleWindow::remaining(100, 100, 10, 0, 120), None);
    }
}
