use super::detection::input::Press;
use super::platform::InputMonitor;
use super::session::{Channels, Session, Update};
use super::user::User;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;

// How many presses can wait while a report is being sent. This
// is enough for a minute of very fast typing and clicking
const MAX_WAITING_PRESSES: usize = 8192;

// The Thread struct is used to run the anti-cheat in
// the background so that the program doesn't freeze
pub struct Thread {
    stop: Option<Sender<()>>,
    updates: Receiver<Update>,
    handle: JoinHandle<()>,

    // Only exists while the anti-cheat is running
    input: Option<InputMonitor>,
}

impl Thread {
    // Start the thread. If the mouse and keyboard can't be
    // checked, the rest of the anti-cheat still works
    pub fn start(user: User, token: String) -> Self {
        let (stop, stop_receiver) = mpsc::channel();
        let (update_sender, updates) = mpsc::channel();
        let (press_sender, presses) = mpsc::sync_channel::<Press>(MAX_WAITING_PRESSES);

        let (input, error) = match InputMonitor::start(press_sender) {
            Ok(input) => (Some(input), None),
            Err(e) => (None, Some(e)),
        };
        let channels = Channels {
            stop: stop_receiver,
            presses,
            updates: update_sender,
        };
        let session = Session::new(user, token, channels, error);

        return Self {
            stop: Some(stop),
            updates,
            handle: std::thread::spawn(move || session.run()),
            input,
        };
    }

    // Stop the thread. The input isn't watched anymore once this returns. The
    // thread wakes up when the sender is dropped, then it sends the
    // stop message and is_finished() returns true.
    pub fn stop(&mut self) {
        self.input = None;
        self.stop = None;
    }

    pub fn is_stopping(&self) -> bool {
        return self.stop.is_none();
    }

    pub fn is_finished(&self) -> bool {
        return self.handle.is_finished();
    }

    // Get the updates that were sent since this was last called
    pub fn updates(&self) -> Vec<Update> {
        return self.updates.try_iter().collect();
    }
}
