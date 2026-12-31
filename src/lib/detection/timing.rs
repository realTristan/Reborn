use std::collections::VecDeque;
use std::time::Duration;

// Worn out mice press the button twice within a few milliseconds. No finger
// is this fast, so the second press isn't used for the checks below
const BOUNCE_TIME: Duration = Duration::from_millis(25);

// A longer pause than this starts over the interval checks
const MAX_PAUSE: Duration = Duration::from_secs(5);

// The rates are the average of this long, so that a short burst doesn't count
const RATE_WINDOW: Duration = Duration::from_secs(5);

// The fastest players reach around 15 presses a second, and around 20 with
// two fingers on the same button. Dragging a finger over the button bounces
// a lot faster than that, but it can't be kept up for a full RATE_WINDOW.
const HIGH_RATE: f64 = 25.0;
const IMPOSSIBLE_RATE: f64 = 60.0;

// How many intervals are compared
const INTERVALS: usize = 50;

// The intervals are only compared once every few presses, because they're almost
// the same as the last time. It keeps the anti-cheat from slowing down the game
const CHECK_EVERY: usize = 10;

// The coefficient of variation (standard deviation / average) of the intervals.
// People are at 5% to 30%, trained drummers with a metronome at around 2.5%.
const MAX_CONSTANT_VARIATION: f64 = 0.02;

// How much the intervals of a repeating sequence can differ from
// the previous repetition, and how many intervals the sequence can have
const MAX_PATTERN_DIFFERENCE: f64 = 0.015;
const MAX_PATTERN_LENGTH: usize = 12;

// Why the timing of the presses can't be from a person
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Signal {
    ImpossibleRate { per_second: f64 },
    HighRate { per_second: f64 },
    ConstantIntervals { milliseconds: f64 },
    RepeatingPattern { length: usize },
}

// The times that a single key or button was pressed at
#[derive(Default)]
pub struct Timing {
    // Every press within the RATE_WINDOW
    recent: VecDeque<Duration>,

    // The presses without the ones from a bouncing button
    recent_filtered: VecDeque<Duration>,
    last_filtered: Option<Duration>,

    // The seconds between the last presses
    intervals: VecDeque<f64>,
    unchecked: usize,
}

impl Timing {
    // Add a press and check the timing
    pub fn add(&mut self, time: Duration) -> Option<Signal> {
        add_recent(&mut self.recent, time);
        self.add_filtered(time);

        let rate: f64 = get_rate(&self.recent);
        if rate >= IMPOSSIBLE_RATE {
            return Some(Signal::ImpossibleRate { per_second: rate });
        }

        let filtered_rate: f64 = self.rate();
        if filtered_rate >= HIGH_RATE {
            return Some(Signal::HighRate {
                per_second: filtered_rate,
            });
        }
        return self.check_intervals();
    }

    // How many times a second the key was pressed
    pub fn rate(&self) -> f64 {
        return get_rate(&self.recent_filtered);
    }

    fn add_filtered(&mut self, time: Duration) {
        let Some(last) = self.last_filtered else {
            self.last_filtered = Some(time);
            add_recent(&mut self.recent_filtered, time);
            return;
        };

        let interval: Duration = time.saturating_sub(last);
        if interval < BOUNCE_TIME {
            return;
        }

        self.last_filtered = Some(time);
        add_recent(&mut self.recent_filtered, time);

        if interval > MAX_PAUSE {
            self.intervals.clear();
            self.unchecked = 0;
            return;
        }

        self.unchecked += 1;
        self.intervals.push_back(interval.as_secs_f64());
        if self.intervals.len() > INTERVALS {
            self.intervals.pop_front();
        }
    }

    fn check_intervals(&mut self) -> Option<Signal> {
        if self.intervals.len() < INTERVALS || self.unchecked < CHECK_EVERY {
            return None;
        }
        self.unchecked = 0;

        let intervals: &[f64] = self.intervals.make_contiguous();
        let average: f64 = get_average(intervals.iter().copied());

        if get_variation(intervals, average) < MAX_CONSTANT_VARIATION {
            return Some(Signal::ConstantIntervals {
                milliseconds: average * 1000.0,
            });
        }

        let length: usize = find_pattern(intervals, average)?;
        return Some(Signal::RepeatingPattern { length });
    }
}

// Add a press, and remove the ones that are too old
fn add_recent(presses: &mut VecDeque<Duration>, time: Duration) {
    presses.push_back(time);
    let oldest: Duration = time.saturating_sub(RATE_WINDOW);

    while presses.front().is_some_and(|press| *press < oldest) {
        presses.pop_front();
    }
}

fn get_rate(presses: &VecDeque<Duration>) -> f64 {
    return presses.len() as f64 / RATE_WINDOW.as_secs_f64();
}

fn get_average(values: impl ExactSizeIterator<Item = f64>) -> f64 {
    let count: f64 = values.len() as f64;
    return values.sum::<f64>() / count;
}

// Get the coefficient of variation
fn get_variation(values: &[f64], average: f64) -> f64 {
    let squares = values.iter().map(|value| (value - average).powi(2));
    return get_average(squares).sqrt() / average;
}

// Find a sequence of intervals that repeats, and return its length
fn find_pattern(intervals: &[f64], average: f64) -> Option<usize> {
    for length in 2..=MAX_PATTERN_LENGTH {
        let repeated: &[f64] = &intervals[length..];

        // How different every interval is from the previous repetition
        let differences = intervals
            .iter()
            .zip(repeated)
            .map(|(previous, current)| (previous - current).abs());

        if get_average(differences) / average < MAX_PATTERN_DIFFERENCE {
            return Some(length);
        }
    }
    return None;
}

#[cfg(test)]
mod tests {
    use super::*;

    // Press the key after every interval, over and over
    // again, and return the first thing that was found
    fn press(milliseconds: &[u64], count: usize) -> Option<Signal> {
        let mut timing = Timing::default();
        let mut time = Duration::ZERO;

        for interval in milliseconds.iter().cycle().take(count) {
            time += Duration::from_millis(*interval);

            if let Some(signal) = timing.add(time) {
                return Some(signal);
            }
        }
        return None;
    }

    #[test]
    fn constant_intervals() {
        let signal = press(&[100], 60);
        assert!(matches!(
            signal,
            Some(Signal::ConstantIntervals { milliseconds }) if (milliseconds - 100.0).abs() < 0.1
        ));

        // There aren't enough presses to be sure
        assert_eq!(press(&[100], INTERVALS), None);
    }

    #[test]
    fn repeating_pattern() {
        assert_eq!(
            press(&[80, 300, 120], 80),
            Some(Signal::RepeatingPattern { length: 3 })
        );
    }

    #[test]
    fn rates() {
        assert!(matches!(
            press(&[30, 40, 33], 300),
            Some(Signal::HighRate { .. } | Signal::RepeatingPattern { .. })
        ));

        // It's found as a high rate first, until there are 5 seconds of it
        let mut timing = Timing::default();
        let signals: Vec<Signal> = (0..2000)
            .filter_map(|i| timing.add(Duration::from_millis(5) * i))
            .collect();
        assert!(matches!(
            signals.last(),
            Some(Signal::ImpossibleRate { .. })
        ));
    }

    #[test]
    fn short_bursts_are_allowed() {
        // Half a second of dragging a finger over the button, then a second of rest
        let mut intervals = vec![12; 40];
        intervals.push(1000);
        intervals.extend([13; 35]);
        intervals.push(1250);
        intervals.extend([11; 30]);
        intervals.push(800);

        assert_eq!(press(&intervals, 100), None);
    }

    #[test]
    fn pauses_start_over() {
        let mut intervals = vec![100; INTERVALS - 1];
        intervals.push(6000);
        assert_eq!(press(&intervals, 1000), None);
    }
}
