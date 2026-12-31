use super::{discord, files, global, system::System, user::User, zip::Zip};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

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
        return Self {
            handle: std::thread::spawn(move || {
                Session { user, token, stop: stop_receiver, logs: log_sender }.run();
            }),
            stop: Some(stop),
            logs,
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

// Everything that's used by the thread
struct Session {
    user: User,
    token: String,
    stop: Receiver<()>,
    logs: Sender<String>,
}

impl Session {
    // Send a message to the UI
    fn log(&self, message: impl std::fmt::Display) {
        let _ = self.logs.send(format!("{}: {message}", global::get_date_time()));
    }

    // Log the error if there is one
    fn check(&self, action: &str, result: Result<(), impl std::fmt::Display>) {
        if let Err(e) = result {
            self.log(format!("Failed to {action}: {e}"));
        }
    }

    // Wait, returns false if the user presses the stop button
    fn wait(&self, seconds: u64) -> bool {
        return self.stop.recv_timeout(Duration::from_secs(seconds)) == Err(RecvTimeoutError::Timeout);
    }

    // Main loop. An error is only logged, so that losing
    // the connection doesn't stop the anti-cheat
    fn run(&self) {
        self.log("Anti-cheat started");
        self.check("send the start message", discord::send_start_message(&self.user, &self.token));

        // Initialize sys and zip variables
        let mut sys: System = match System::new() {
            Ok(sys) => sys,
            Err(e) => {
                self.log(format!("Failed to read the system info: {e}"));
                return self.check("send the stop message", discord::send_stop_message(&self.user, &self.token));
            }
        };
        let mut zip: Option<Zip> = match Zip::new(std::path::Path::new(".")) {
            Ok(zip) => Some(zip),
            Err(e) => {
                self.log(format!("Failed to create the zip file: {e}"));
                None
            }
        };

        // Until the user presses the stop button, wait
        // for 10 seconds, send the data, then wait for 50 seconds
        while self.wait(10) {
            self.send_data(&mut sys, &mut zip);
            if !self.wait(50) {
                break;
            }
        }

        if let Some(zip) = zip {
            match zip.finish() {
                Ok(path) => self.log(format!("Saved a copy of the data to {}", path.display())),
                Err(e) => self.log(format!("Failed to save the zip file: {e}")),
            }
        }
        self.check("send the stop message", discord::send_stop_message(&self.user, &self.token));
        self.log("Anti-cheat stopped");
    }

    // Send the system info and a screenshot, and add them to the zip file
    fn send_data(&self, sys: &mut System, zip: &mut Option<Zip>) {
        let sys_info: Vec<u8> = sys.info().to_string().into_bytes();
        let image: Option<Vec<u8>> = match files::capture_image() {
            Ok(image) => Some(image),
            Err(e) => {
                self.log(format!("Failed to take a screenshot: {e}"));
                None
            }
        };

        if let Some(zip) = zip {
            let name: String = global::get_date_time();
            self.check("save the data", zip.add_file(&format!("{name}.json"), &sys_info));
            if let Some(image) = &image {
                self.check("save the data", zip.add_file(&format!("{name}.png"), image));
            }
        }

        // Encode the files, then send them to discord
        let image: Option<String> = image.map(|image| files::encode_png(&image));
        match discord::send_files(&self.user, &self.token, image.as_deref(), &files::encode_json(&sys_info)) {
            Ok(_) => self.log("Sent the running programs and a screenshot"),
            Err(e) => self.log(format!("Failed to send the data: {e}")),
        }
    }
}
