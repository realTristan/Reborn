use reqwest::Method;
use serde_json::Value;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

// The screenshots are kept in memory until they're sent, so there's a limit
const MAX_REPORTS: usize = 10;

// How long to wait before trying to connect again
const RETRY_AFTER: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReportKind {
    Start,
    Data,
    Stop,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub kind: ReportKind,
    pub message: Value,
}

impl Report {
    // Get the endpoint of the server that the report is sent to
    pub fn endpoint(&self, token: &str) -> (Method, String) {
        return match self.kind {
            ReportKind::Start => (Method::PUT, format!("/session/{token}")),
            ReportKind::Data => (Method::POST, format!("/message/{token}")),
            ReportKind::Stop => (Method::POST, format!("/session/{token}/stop")),
        };
    }
}

// The reports that weren't sent yet. When the server
// can't be reached they stay in here until it's back
#[derive(Default)]
pub struct Outbox {
    reports: VecDeque<Report>,
    retry_at: Option<Instant>,
}

impl Outbox {
    // Add a report. Returns false if the oldest one had to be removed
    pub fn add(&mut self, report: Report) -> bool {
        self.reports.push_back(report);

        if self.reports.len() <= MAX_REPORTS {
            return true;
        }

        // The start is kept, because the session can't start without it
        let is_start: bool = self.reports[0].kind == ReportKind::Start;
        self.reports.remove(usize::from(is_start));
        return false;
    }

    // Get the next report, unless it's too early to connect again
    pub fn next(&self, now: Instant) -> Option<&Report> {
        if self.retry_at.is_some_and(|retry_at| now < retry_at) {
            return None;
        }
        return self.reports.front();
    }

    // Remove the report that was returned by next()
    pub fn remove(&mut self) {
        self.reports.pop_front();
        self.retry_at = None;
    }

    pub fn retry_later(&mut self, now: Instant) {
        self.retry_at = Some(now + RETRY_AFTER);
    }

    // Don't wait before connecting again
    pub fn retry_now(&mut self) {
        self.retry_at = None;
    }

    pub fn is_offline(&self) -> bool {
        return self.retry_at.is_some();
    }

    pub fn len(&self) -> usize {
        return self.reports.len();
    }

    pub fn clear(&mut self) {
        self.reports.clear();
        self.retry_at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn create_report(kind: ReportKind, number: usize) -> Report {
        let message = json!(number);
        return Report { kind, message };
    }

    #[test]
    fn keeps_the_order() {
        let now = Instant::now();
        let mut outbox = Outbox::default();
        outbox.add(create_report(ReportKind::Start, 0));
        outbox.add(create_report(ReportKind::Data, 1));

        assert_eq!(outbox.next(now).unwrap().message, 0);
        outbox.remove();
        assert_eq!(outbox.next(now).unwrap().message, 1);
        outbox.remove();
        assert_eq!(outbox.next(now), None);
    }

    #[test]
    fn waits_before_connecting_again() {
        let now = Instant::now();
        let mut outbox = Outbox::default();
        outbox.add(create_report(ReportKind::Start, 0));

        outbox.retry_later(now);
        assert!(outbox.is_offline());
        assert_eq!(outbox.next(now), None);
        assert!(outbox.next(now + RETRY_AFTER).is_some());

        outbox.retry_now();
        assert!(outbox.next(now).is_some());
    }

    #[test]
    fn removes_old_reports_but_not_the_start() {
        let mut outbox = Outbox::default();
        assert!(outbox.add(create_report(ReportKind::Start, 0)));

        for number in 1..MAX_REPORTS {
            assert!(outbox.add(create_report(ReportKind::Data, number)));
        }
        assert!(!outbox.add(create_report(ReportKind::Data, MAX_REPORTS)));

        let now = Instant::now();
        assert_eq!(outbox.len(), MAX_REPORTS);
        assert_eq!(outbox.next(now).unwrap().kind, ReportKind::Start);
        outbox.remove();
        assert_eq!(outbox.next(now).unwrap().message, 2);
    }

    // The start was already sent, so the first report is just the oldest one
    #[test]
    fn keeps_the_newest_reports() {
        let mut outbox = Outbox::default();

        for number in 0..=MAX_REPORTS {
            outbox.add(create_report(ReportKind::Data, number));
        }

        assert_eq!(outbox.len(), MAX_REPORTS);
        assert_eq!(outbox.next(Instant::now()).unwrap().message, 1);
    }
}
