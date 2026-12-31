#![allow(special_module_name)]

use iced::{window, Element, Subscription, Task, Theme};
use std::time::Duration;
mod lib;
mod pages;
use lib::{global, thread::Thread, user::{self, User}};

// How many messages to show on the home page
const MAX_LOGS: usize = 8;

// Run the pages
fn main() -> iced::Result {
    // Load the .env file if there is one
    dotenvy::dotenv().ok();

    iced::application(Page::new, Page::update, Page::view)
        .title("Reborn Anti-Cheat")
        .theme(Theme::Dark)
        .default_font(iced::Font::with_name("Fira Sans")) // This font is included with iced
        .subscription(Page::subscription)
        .window(window::Settings {
            size: iced::Size::new(500.0, 500.0),
            min_size: Some(iced::Size::new(500.0, 500.0)),
            ..Default::default()
        })
        .exit_on_close_request(false)
        .run()
}

// Handle User Input Changes
#[derive(Debug, Clone)]
pub enum App {
    NameInputChanged(String),
    TokenInputChanged(String),
    LoginPressed,
    LoginFinished(Result<Option<User>, String>),
    RegisterPressed,
    RegisterFinished(Result<User, String>),
    StartPressed,
    StopPressed,
    Tick,
    CloseRequested,
}

// The page that's currently shown
#[derive(Debug, PartialEq)]
pub enum Screen {
    // Logging in, or it failed if there's an error
    Login,
    Register,
    Home,
}

// Page struct
pub struct Page {
    screen: Screen,
    loading: bool,
    name: String,
    token: String,
    error: String,
    logs: Vec<String>,
    user: Option<User>,
    thread: Option<Thread>,
    closing: bool,
}

// Run a function that uses the network without freezing the UI
fn run_blocking<T: Send + 'static>(
    func: impl FnOnce() -> Result<T, String> + Send + 'static,
    message: impl Fn(Result<T, String>) -> App + Send + 'static,
) -> Task<App> {
    return Task::perform(tokio::task::spawn_blocking(func), move |result| {
        message(result.unwrap_or_else(|e| Err(e.to_string())))
    });
}

// Implementation for the Page struct
impl Page {
    // Set the default values for the struct, and login with the hwid
    fn new() -> (Self, Task<App>) {
        let page = Self {
            screen: Screen::Login,
            loading: false,
            name: String::new(),
            token: String::new(),
            error: String::new(),
            logs: Vec::new(),
            user: None,
            thread: None,
            closing: false,
        };
        return (page, Task::done(App::LoginPressed));
    }

    // Render the window
    fn view(&self) -> Element<'_, App> {
        return match self.screen {
            Screen::Login => pages::login::render(self),
            Screen::Register => pages::register::render(self),
            Screen::Home => pages::home::render(self),
        };
    }

    // Update the logs while the anti-cheat is running, and
    // listen for when the user closes the window
    fn subscription(&self) -> Subscription<App> {
        let tick = match self.thread {
            Some(_) => iced::time::every(Duration::from_millis(250)).map(|_| App::Tick),
            None => Subscription::none(),
        };
        return Subscription::batch([tick, window::close_requests().map(|_| App::CloseRequested)]);
    }

    // Add a message to the logs, and remove the oldest ones
    fn log(&mut self, message: String) {
        self.logs.push(message);
        let extra: usize = self.logs.len().saturating_sub(MAX_LOGS);
        self.logs.drain(..extra);
    }

    // Handle the user input updates
    fn update(&mut self, app: App) -> Task<App> {
        // Match app for ui updates
        match app {
            App::NameInputChanged(name) => self.name = name,
            App::TokenInputChanged(token) => self.token = token,
            App::LoginPressed if !self.loading => {
                self.loading = true;
                self.error.clear();
                return run_blocking(user::login, App::LoginFinished);
            }
            App::LoginFinished(result) => {
                self.loading = false;
                match result {
                    Err(e) => self.error = e,
                    Ok(None) => self.screen = Screen::Register,
                    Ok(Some(user)) => self.show_home(user),
                }
            }
            App::RegisterPressed if !self.loading => {
                if let Err(e) = user::is_valid_name(&self.name) {
                    self.error = e;
                    return Task::none();
                }
                self.loading = true;
                self.error.clear();
                let name: String = self.name.clone();
                return run_blocking(move || user::register(name), App::RegisterFinished);
            }
            App::RegisterFinished(result) => {
                self.loading = false;
                match result {
                    Err(e) => self.error = e,
                    Ok(user) => self.show_home(user),
                }
            }
            App::StartPressed => self.start(),
            App::StopPressed => self.stop(),
            App::Tick => return self.update_thread(),
            // Send the stop message before closing. If the user
            // closes the window again, don't wait for it.
            App::CloseRequested => {
                if self.thread.is_none() || self.closing {
                    return iced::exit();
                }
                self.closing = true;
                self.stop();
                self.log(String::from("Closing once the stop message is sent. Close again to skip it"));
            }
            App::LoginPressed | App::RegisterPressed => (),
        }
        return Task::none();
    }

    fn show_home(&mut self, user: User) {
        self.error.clear();
        self.user = Some(user);
        self.screen = Screen::Home;
    }

    // Start the anti-cheat
    fn start(&mut self) {
        let Some(user) = &self.user else { return };
        if self.thread.is_some() {
            return;
        }

        // The tokens are a sha256 hash
        let token: String = self.token.trim().to_string();
        if token.len() != 64 || !token.chars().all(|c| c.is_ascii_hexdigit()) {
            return self.log(format!("{}: Enter a valid vac token first", global::get_date_time()));
        }
        self.logs.clear();
        self.thread = Some(Thread::start(user.clone(), token));
    }

    // Stop the anti-cheat
    fn stop(&mut self) {
        if let Some(thread) = &mut self.thread {
            thread.stop();
        }
    }

    // Show the new logs, and remove the thread once it's finished
    fn update_thread(&mut self) -> Task<App> {
        let Some(thread) = &self.thread else { return Task::none() };
        let finished: bool = thread.is_finished();
        for message in thread.logs() {
            self.log(message);
        }
        if finished {
            self.thread = None;
            if self.closing {
                return iced::exit();
            }
        }
        return Task::none();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> Page {
        let (mut page, _) = Page::new();
        let user = User { name: String::from("tristan"), bearer: String::from("hwid") };
        let _ = page.update(App::LoginFinished(Ok(Some(user))));
        return page;
    }

    #[test]
    fn login() {
        assert_eq!(home().screen, Screen::Home);

        let (mut page, _) = Page::new();
        let _ = page.update(App::LoginFinished(Err(String::from("offline"))));
        assert_eq!((&page.screen, page.error.as_str()), (&Screen::Login, "offline"));
        let _ = page.update(App::LoginFinished(Ok(None)));
        assert_eq!(page.screen, Screen::Register);
        let _ = page.update(App::RegisterPressed);
        assert!(page.error.contains("at least 3"));
    }

    #[test]
    fn requires_a_token() {
        let mut page = home();
        for token in ["", "abc", "../account/login"] {
            let _ = page.update(App::TokenInputChanged(token.to_string()));
            let _ = page.update(App::StartPressed);
            assert!(page.thread.is_none());
        }
        for _ in 0..20 {
            let _ = page.update(App::StartPressed);
        }
        assert_eq!(page.logs.len(), MAX_LOGS);
    }

    // The messages can't be sent, but it still has to start and stop without
    // freezing the UI. The zip is saved to the current folder, so remove it
    #[test]
    fn start_and_stop() {
        let mut page = home();
        for _ in 0..2 {
            let _ = page.update(App::TokenInputChanged("a".repeat(64)));
            let time = std::time::Instant::now();
            let _ = page.update(App::StartPressed);
            let _ = page.update(App::StopPressed);
            assert!(time.elapsed() < Duration::from_secs(1));
            while page.thread.is_some() {
                assert!(time.elapsed() < Duration::from_secs(30));
                std::thread::sleep(Duration::from_millis(20));
                let _ = page.update(App::Tick);
            }
            assert!(page.logs.iter().any(|log| log.contains("Failed to send the start message")), "{:?}", page.logs);
            assert!(page.logs.last().unwrap().ends_with("Anti-cheat stopped"));
            for log in &page.logs {
                if let Some((_, path)) = log.split_once("Saved a copy of the data to ") {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
    }
}
