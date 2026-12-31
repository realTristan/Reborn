use super::checks::Checks;
use super::detection::finding::{Finding, Severity};
use super::detection::input::Press;
use super::detection::macros::InputSummary;
use super::http::{self, Error};
use super::outbox::{Outbox, Report, ReportKind};
use super::{discord, global, platform, system::System, user::User, zip::Zip};
use serde_json::{Value, json};
use std::fmt::Display;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::{Duration, Instant};

// The first report is sent after 10 seconds, and then once a minute
const FIRST_REPORT: Duration = Duration::from_secs(10);
const REPORT_INTERVAL: Duration = Duration::from_secs(60);

// How often to read the input and check whether something has to be sent
const CHECK_INTERVAL: Duration = Duration::from_millis(250);

// How often to try to send the last reports before giving up
const LAST_ATTEMPTS: usize = 3;
const LAST_ATTEMPT_INTERVAL: Duration = Duration::from_secs(2);

// The zip file is saved in the folder that the program was started from
const ZIP_FOLDER: &str = ".";
const FINDINGS_FILE: &str = "findings.json";

// The response of the server when a token can't be used anymore
const INVALID_TOKEN: &str = "Token invalid or expired";

// What the session tells the UI
#[derive(Debug, Clone, PartialEq)]
pub enum Update {
    Log(String),
    Connected(bool),
}

// How the session is connected to the rest of the program
pub struct Channels {
    // The other side is dropped when the user presses the stop button
    pub stop: Receiver<()>,
    pub presses: Receiver<Press>,
    pub updates: Sender<Update>,
}

// Everything that happens between pressing start and stop. An error is only
// logged, so that losing the connection doesn't stop the anti-cheat
pub struct Session {
    user: User,
    token: String,
    channels: Channels,
    checks: Checks,
    outbox: Outbox,
    zip: Option<Zip>,

    // Why the mouse and keyboard can't be checked
    input_error: Option<String>,

    // Whether the server doesn't accept the token
    is_rejected: bool,
}

impl Session {
    pub fn new(user: User, token: String, channels: Channels, input_error: Option<String>) -> Self {
        return Self {
            user,
            token,
            channels,
            checks: Checks::new(),
            outbox: Outbox::default(),
            zip: None,
            input_error,
            is_rejected: false,
        };
    }

    pub fn run(mut self) {
        self.log("Anti-cheat started");
        self.zip = self.check("create the zip file", Zip::new(Path::new(ZIP_FOLDER)));

        self.add_start_report();
        self.report_until_stopped();

        if !self.is_rejected {
            self.add_stop_report();
            self.send_last_reports();
        }
        self.finish_zip();
        self.log("Anti-cheat stopped");
    }

    // Main loop. Runs until the user presses the stop button
    fn report_until_stopped(&mut self) {
        let mut system: Option<System> = self.check("read the system info", System::new());
        let mut next_report: Instant = Instant::now() + FIRST_REPORT;

        while !self.is_rejected && self.wait(CHECK_INTERVAL) {
            self.read_presses();

            if Instant::now() >= next_report {
                next_report = Instant::now() + REPORT_INTERVAL;
                self.add_data_report(system.as_mut());
            }
            self.send_reports();
        }
    }

    // Wait, returns false if the user presses the stop button
    fn wait(&self, duration: Duration) -> bool {
        return self.channels.stop.recv_timeout(duration) == Err(RecvTimeoutError::Timeout);
    }

    fn is_stopped(&self) -> bool {
        return self.channels.stop.try_recv() == Err(TryRecvError::Disconnected);
    }

    fn read_presses(&mut self) {
        for press in self.channels.presses.try_iter() {
            self.checks.add_press(press);
        }
    }

    // Create the reports
    fn add_start_report(&mut self) {
        let hardware = platform::read_hardware();
        let mut findings: Vec<Finding> = self.checks.check_hardware(&hardware);
        findings.extend(self.check_input_error());

        let mut message: Value = discord::create_start_message(&self.user.name, &findings);
        message["hardware"] = hardware.hash_parts();
        self.add_report(ReportKind::Start, message);
    }

    // The host has to know if there's nothing that looks for macros
    fn check_input_error(&mut self) -> Option<Finding> {
        let error: String = self.input_error.take()?;
        self.log(format!("The mouse and keyboard can't be checked: {error}"));

        let reason = "The mouse and keyboard can't be checked for macros on this computer";
        return Some(Finding::new("input_error", Severity::Info, reason));
    }

    // The system info, a screenshot, and what was found during the last minute
    fn add_data_report(&mut self, system: Option<&mut System>) {
        let (info, processes) = match system {
            Some(system) => (system.info(), system.process_names()),
            None => (Value::Null, Vec::new()),
        };
        let adapters = platform::read_adapters();

        // Reading all of this can take a moment. If the user pressed stop, there can't be a
        // screenshot anymore, and what happened before that is in the stop message
        if self.is_stopped() {
            return;
        }
        let (input, findings) = self.checks.check_activity(&processes, &adapters);

        let report: Vec<u8> = create_report_file(info, &input, &findings);
        let screenshot: Option<Vec<u8>> =
            self.check("take a screenshot", platform::take_screenshot());
        self.save_data(&report, screenshot.as_deref());

        let message: Value = discord::create_data_message(
            &self.user.name,
            &input,
            &findings,
            &report,
            screenshot.as_deref(),
        );
        self.add_report(ReportKind::Data, message);
    }

    // The input hooks are already removed here, so
    // this only has what happened before stop was pressed
    fn add_stop_report(&mut self) {
        self.read_presses();
        let (input, findings) = self.checks.check_activity(&[], &[]);

        let message: Value = discord::create_stop_message(&self.user.name, &input, &findings);
        self.add_report(ReportKind::Stop, message);
    }

    fn add_report(&mut self, kind: ReportKind, message: Value) {
        if !self.outbox.add(Report { kind, message }) {
            self.log("Too many reports are waiting, so the oldest one is only in the zip file");
        }
    }

    // Send the reports that are waiting, until one of them can't be sent
    fn send_reports(&mut self) {
        while let Some(report) = self.outbox.next(Instant::now()) {
            let kind: ReportKind = report.kind;
            let (method, path) = report.endpoint(&self.token);

            match http::send(method, &path, &self.user.bearer, &report.message) {
                Ok(response) => self.handle_sent(kind, &response),
                Err(Error::Rejected(reason)) => self.handle_rejected(kind, &reason),
                Err(Error::Unavailable(reason)) => {
                    self.handle_unavailable(&reason);
                    return;
                }
            }
        }
    }

    // Try to send everything before the anti-cheat stops
    fn send_last_reports(&mut self) {
        for attempt in 0..LAST_ATTEMPTS {
            if attempt > 0 {
                std::thread::sleep(LAST_ATTEMPT_INTERVAL);
            }

            self.outbox.retry_now();
            self.send_reports();

            if self.outbox.len() == 0 {
                return;
            }
        }

        let count: usize = self.outbox.len();
        self.log(format!(
            "Reports that could not be sent to the host: {count}"
        ));
    }

    fn handle_sent(&mut self, kind: ReportKind, response: &Value) {
        let was_offline: bool = self.outbox.is_offline();
        self.outbox.remove();
        self.update(Update::Connected(true));

        if was_offline {
            self.log("Connected to the server again");
        }

        self.log(match kind {
            ReportKind::Start => "The host was told that you started",
            ReportKind::Data => "Sent a report",
            ReportKind::Stop => "The host was told that you stopped",
        });

        let findings: Vec<Finding> = Finding::from_response(response);
        self.checks.add_history(&findings);
    }

    fn handle_unavailable(&mut self, reason: &str) {
        if !self.outbox.is_offline() {
            self.log(format!("{reason}. Trying again until it works"));
        }
        self.outbox.retry_later(Instant::now());
        self.update(Update::Connected(false));
    }

    // Without a valid token nothing can be sent, so the session ends
    fn handle_rejected(&mut self, kind: ReportKind, reason: &str) {
        self.outbox.remove();
        self.update(Update::Connected(true));

        if reason == INVALID_TOKEN {
            self.log("The vac token is wrong or expired. Ask the host for a new one");
        } else {
            self.log(format!("The report could not be sent: {reason}"));
        }

        if reason == INVALID_TOKEN || kind == ReportKind::Start {
            self.is_rejected = true;
            self.outbox.clear();
        }
    }

    // Add a copy of the report to the zip file
    fn save_data(&self, report: &[u8], screenshot: Option<&[u8]>) {
        let name: String = global::get_date_time();
        self.save_file(&format!("{name}.json"), report);

        if let Some(screenshot) = screenshot {
            self.save_file(&format!("{name}.png"), screenshot);
        }
    }

    fn save_file(&self, name: &str, data: &[u8]) {
        if let Some(zip) = &self.zip {
            let saved = zip.add_file(name, data);
            self.check("save the data", saved);
        }
    }

    fn finish_zip(&self) {
        let history: String = self.checks.history().to_string();
        self.save_file(FINDINGS_FILE, history.as_bytes());

        if let Some(zip) = &self.zip {
            let path = zip.path.display();
            self.log(format!("Saved a copy of the data to {path}"));
        }
    }

    // Send a message to the UI
    fn log(&self, message: impl Display) {
        let time: String = global::get_local_time();
        self.update(Update::Log(format!("{time}: {message}")));
    }

    fn update(&self, update: Update) {
        // This only fails if the window was already closed
        let _ = self.channels.updates.send(update);
    }

    // Get the value of a result, or log the error if there is one
    fn check<T>(&self, action: &str, result: Result<T, impl Display>) -> Option<T> {
        return match result {
            Ok(value) => Some(value),
            Err(e) => {
                self.log(format!("Failed to {action}: {e}"));
                None
            }
        };
    }
}

// The file that's sent and saved with every report
fn create_report_file(mut info: Value, input: &InputSummary, findings: &[Finding]) -> Vec<u8> {
    let findings: Vec<Value> = findings.iter().map(Finding::to_json).collect();

    info["input"] = input.to_json();
    info["findings"] = json!(findings);
    return info.to_string().into_bytes();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lib::detection::input::Device;
    use std::sync::mpsc;

    fn create_session() -> (Session, Sender<()>, Receiver<Update>) {
        let user = User {
            name: String::from("tristan"),
            bearer: String::from("hwid"),
        };
        let (stop_sender, stop) = mpsc::channel();
        let (updates, update_receiver) = mpsc::channel();
        let (_, presses) = mpsc::channel();

        let channels = Channels {
            stop,
            presses,
            updates,
        };
        let session = Session::new(user, "a".repeat(64), channels, None);
        return (session, stop_sender, update_receiver);
    }

    #[test]
    fn nothing_is_captured_after_stop() {
        let (mut session, stop, _updates) = create_session();
        session.add_data_report(None);
        assert_eq!(session.outbox.len(), 1);

        session.checks.add_press(Press {
            device: Device::Mouse,
            slot: 0,
            time: Duration::ZERO,
            injected: false,
        });
        drop(stop);
        session.add_data_report(None);
        assert_eq!(session.outbox.len(), 1);

        // The host still gets what happened before stop was pressed
        let (input, _) = session.checks.check_activity(&[], &[]);
        assert_eq!(input.mouse.presses, 1);
    }

    #[test]
    fn a_rejected_report_means_that_the_server_is_back() {
        let (mut session, _stop, updates) = create_session();
        session.handle_unavailable("offline");
        session.handle_rejected(ReportKind::Data, "Failed to send message");

        let connected = updates.try_iter().filter_map(|update| match update {
            Update::Connected(is_connected) => Some(is_connected),
            Update::Log(_) => None,
        });
        assert_eq!(connected.last(), Some(true));
    }
}
