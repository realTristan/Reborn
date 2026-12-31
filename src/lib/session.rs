use super::{discord, files, global, system::System, user::User, zip::Zip};
use std::fmt::Display;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

// The data is sent once a minute
const WAIT_BEFORE_SENDING: Duration = Duration::from_secs(10);
const WAIT_AFTER_SENDING: Duration = Duration::from_secs(50);

// The zip file is saved in the folder that the program was started from
const ZIP_FOLDER: &str = ".";

// Everything that happens between pressing start and stop. An error is only
// logged, so that losing the connection doesn't stop the anti-cheat
pub struct Session {
    user: User,
    token: String,
    stop: Receiver<()>,
    logs: Sender<String>,
}

impl Session {
    pub fn new(user: User, token: String, stop: Receiver<()>, logs: Sender<String>) -> Self {
        return Self {
            user,
            token,
            stop,
            logs,
        };
    }

    pub fn run(&self) {
        self.log("Anti-cheat started");
        let started = discord::send_start_message(&self.user, &self.token);
        self.check("send the start message", started);

        if let Some(sys) = self.check("read the system info", System::new()) {
            self.send_until_stopped(sys);
        }

        let stopped = discord::send_stop_message(&self.user, &self.token);
        self.check("send the stop message", stopped);
        self.log("Anti-cheat stopped");
    }

    // Main loop. Runs until the user presses the stop button
    fn send_until_stopped(&self, mut sys: System) {
        let mut zip: Option<Zip> =
            self.check("create the zip file", Zip::new(Path::new(ZIP_FOLDER)));

        while self.wait(WAIT_BEFORE_SENDING) {
            self.send_data(&mut sys, zip.as_mut());

            if !self.wait(WAIT_AFTER_SENDING) {
                break;
            }
        }

        if let Some(zip) = zip {
            self.finish_zip(zip);
        }
    }

    // Wait, returns false if the user presses the stop button
    fn wait(&self, duration: Duration) -> bool {
        return self.stop.recv_timeout(duration) == Err(RecvTimeoutError::Timeout);
    }

    // Send the system info and a screenshot, and add them to the zip file
    fn send_data(&self, sys: &mut System, zip: Option<&mut Zip>) {
        let sys_info: Vec<u8> = sys.info().to_string().into_bytes();
        let image: Option<Vec<u8>> = self.check("take a screenshot", files::capture_image());

        if let Some(zip) = zip {
            self.save_data(zip, &sys_info, image.as_deref());
        }

        // Encode the files, then send them to discord
        let sys_info: String = files::encode_json(&sys_info);
        let image: Option<String> = image.map(|image| files::encode_png(&image));
        let sent = discord::send_files(&self.user, &self.token, image.as_deref(), &sys_info);

        if self.check("send the data", sent).is_some() {
            self.log("Sent the running programs and a screenshot");
        }
    }

    // Add a copy of the data to the zip file
    fn save_data(&self, zip: &mut Zip, sys_info: &[u8], image: Option<&[u8]>) {
        let name: String = global::get_date_time();
        let sys_info_saved = zip.add_file(&format!("{name}.json"), sys_info);
        self.check("save the data", sys_info_saved);

        if let Some(image) = image {
            let image_saved = zip.add_file(&format!("{name}.png"), image);
            self.check("save the data", image_saved);
        }
    }

    fn finish_zip(&self, zip: Zip) {
        if let Some(path) = self.check("save the zip file", zip.finish()) {
            self.log(format!("Saved a copy of the data to {}", path.display()));
        }
    }

    // Send a message to the UI
    fn log(&self, message: impl Display) {
        let time: String = global::get_date_time();

        // This only fails if the window was already closed
        let _ = self.logs.send(format!("{time}: {message}"));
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
