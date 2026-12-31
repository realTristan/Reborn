use super::{session::Session, user::User};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;

// The Thread struct is used to run the anti-cheat in
// the background so that the program doesn't freeze
pub struct Thread {
    stop: Option<Sender<()>>,
    logs: Receiver<String>,
    handle: JoinHandle<()>,
}

impl Thread {
    // Start the thread
    pub fn start(user: User, token: String) -> Self {
        let (stop, stop_receiver) = mpsc::channel();
        let (log_sender, logs) = mpsc::channel();
        let session = Session::new(user, token, stop_receiver, log_sender);

        return Self {
            stop: Some(stop),
            logs,
            handle: std::thread::spawn(move || session.run()),
        };
    }

    // Stop the thread. It wakes up when the sender is dropped, then
    // it sends the stop message and is_finished() returns true.
    pub fn stop(&mut self) {
        self.stop = None;
    }

    pub fn is_stopping(&self) -> bool {
        return self.stop.is_none();
    }

    pub fn is_finished(&self) -> bool {
        return self.handle.is_finished();
    }

    // Get the messages that were logged since this was last called
    pub fn logs(&self) -> Vec<String> {
        return self.logs.try_iter().collect();
    }
}
