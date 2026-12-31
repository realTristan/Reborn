use crate::lib::{
    auth, global,
    session::Update,
    thread::Thread,
    user::{self, User},
};
use crate::pages;
use iced::{Element, Subscription, Task, window};
use std::time::Duration;

// How many messages to show on the home page
const MAX_LOGS: usize = 10;

// How often to check for new messages while the anti-cheat is running
const TICK_INTERVAL: Duration = Duration::from_millis(250);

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
#[derive(Debug, Default, PartialEq)]
pub enum Screen {
    // Logging in, or it failed if there's an error
    #[default]
    Login,
    Register,
    Home,
}

// Page struct
#[derive(Default)]
pub struct Page {
    pub screen: Screen,
    pub loading: bool,
    pub name: String,
    pub token: String,
    pub error: String,
    pub logs: Vec<String>,
    pub user: Option<User>,
    pub thread: Option<Thread>,
    pub is_connected: bool,
    closing: bool,
}

// Run a function that uses the network without freezing the UI
fn run_blocking<T: Send + 'static>(
    function: impl FnOnce() -> Result<T, String> + Send + 'static,
    message: impl Fn(Result<T, String>) -> App + Send + 'static,
) -> Task<App> {
    let task = tokio::task::spawn_blocking(function);

    return Task::perform(task, move |result| {
        // The task only fails if the function panicked
        let result = result.unwrap_or_else(|e| Err(e.to_string()));
        return message(result);
    });
}

// Implementation for the Page struct
impl Page {
    // Set the default values for the struct, and login with the hwid
    pub fn new() -> (Self, Task<App>) {
        return (Self::default(), Task::done(App::LoginPressed));
    }

    // Render the window
    pub fn view(&self) -> Element<'_, App> {
        return match self.screen {
            Screen::Login => pages::login::render(self),
            Screen::Register => pages::register::render(self),
            Screen::Home => pages::home::render(self),
        };
    }

    // Update the logs while the anti-cheat is running, and
    // listen for when the user closes the window
    pub fn subscription(&self) -> Subscription<App> {
        let close = window::close_requests().map(|_| App::CloseRequested);
        if self.thread.is_none() {
            return close;
        }

        let tick = iced::time::every(TICK_INTERVAL).map(|_| App::Tick);
        return Subscription::batch([tick, close]);
    }

    // Handle the user input updates
    pub fn update(&mut self, app: App) -> Task<App> {
        match app {
            App::NameInputChanged(name) => self.name = name,
            App::TokenInputChanged(token) => self.token = token,
            App::LoginFinished(result) => self.finish_login(result),
            App::RegisterFinished(result) => self.finish_register(result),
            App::StartPressed => self.start(),
            App::StopPressed => self.stop(),

            App::LoginPressed => return self.login(),
            App::RegisterPressed => return self.register(),
            App::Tick => return self.update_thread(),
            App::CloseRequested => return self.close(),
        }
        return Task::none();
    }

    // Show that the program is waiting for the server
    fn start_loading(&mut self) {
        self.loading = true;
        self.error.clear();
    }

    fn login(&mut self) -> Task<App> {
        if self.loading {
            return Task::none();
        }

        self.start_loading();
        return run_blocking(user::login, App::LoginFinished);
    }

    // The user has to register if there's no account for their hwid
    fn finish_login(&mut self, result: Result<Option<User>, String>) {
        self.loading = false;

        match result {
            Ok(Some(user)) => self.show_home(user),
            Ok(None) => self.screen = Screen::Register,
            Err(e) => self.error = e,
        }
    }

    fn register(&mut self) -> Task<App> {
        if self.loading {
            return Task::none();
        }

        if let Err(e) = user::is_valid_name(&self.name) {
            self.error = e;
            return Task::none();
        }

        self.start_loading();
        let name: String = self.name.clone();
        return run_blocking(move || user::register(name), App::RegisterFinished);
    }

    fn finish_register(&mut self, result: Result<User, String>) {
        self.loading = false;

        match result {
            Ok(user) => self.show_home(user),
            Err(e) => self.error = e,
        }
    }

    fn show_home(&mut self, user: User) {
        self.error.clear();
        self.user = Some(user);
        self.screen = Screen::Home;
    }

    // Add a message to the logs, and remove the oldest ones
    fn log(&mut self, message: String) {
        self.logs.push(message);

        let extra: usize = self.logs.len().saturating_sub(MAX_LOGS);
        self.logs.drain(..extra);
    }

    // Start the anti-cheat
    fn start(&mut self) {
        if self.thread.is_some() {
            return;
        }

        let Some(user) = self.user.clone() else {
            return;
        };

        let token: String = self.token.trim().to_string();
        if !auth::is_valid_token(&token) {
            let time: String = global::get_local_time();
            self.log(format!("{time}: Enter a valid vac token first"));
            return;
        }

        self.logs.clear();
        self.is_connected = true;
        self.thread = Some(Thread::start(user, token));
    }

    // Stop the anti-cheat
    fn stop(&mut self) {
        if let Some(thread) = &mut self.thread {
            thread.stop();
        }
    }

    // Show the new logs, and remove the thread once it's finished
    fn update_thread(&mut self) -> Task<App> {
        let Some(thread) = &self.thread else {
            return Task::none();
        };

        // Check this before reading the updates so that the last ones aren't missed
        let finished: bool = thread.is_finished();
        for update in thread.updates() {
            self.show_update(update);
        }

        if !finished {
            return Task::none();
        }

        self.thread = None;
        if self.closing {
            return iced::exit();
        }
        return Task::none();
    }

    fn show_update(&mut self, update: Update) {
        match update {
            Update::Log(message) => self.log(message),
            Update::Connected(is_connected) => self.is_connected = is_connected,
        }
    }

    // Send the stop message before closing. If the user
    // closes the window again, don't wait for it.
    fn close(&mut self) -> Task<App> {
        if self.thread.is_none() || self.closing {
            return iced::exit();
        }

        self.closing = true;
        self.stop();
        self.log(String::from(
            "Closing once the stop message is sent. Close again to skip it",
        ));
        return Task::none();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    const SAVED_MESSAGE: &str = "Saved a copy of the data to ";

    fn create_home_page() -> Page {
        let user = User {
            name: String::from("tristan"),
            bearer: String::from("hwid"),
        };

        let (mut page, _) = Page::new();
        let _ = page.update(App::LoginFinished(Ok(Some(user))));
        return page;
    }

    // Update the page until the anti-cheat has stopped
    fn wait_until_stopped(page: &mut Page) {
        let started = Instant::now();

        while page.thread.is_some() {
            assert!(started.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(20));
            let _ = page.update(App::Tick);
        }
    }

    // The zip is saved to the current folder
    fn remove_saved_zips(page: &Page) {
        for log in &page.logs {
            if let Some((_, path)) = log.split_once(SAVED_MESSAGE) {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    #[test]
    fn login() {
        assert_eq!(create_home_page().screen, Screen::Home);

        let (mut page, _) = Page::new();
        let _ = page.update(App::LoginFinished(Err(String::from("offline"))));
        assert_eq!(page.screen, Screen::Login);
        assert_eq!(page.error, "offline");

        let _ = page.update(App::LoginFinished(Ok(None)));
        assert_eq!(page.screen, Screen::Register);

        let _ = page.update(App::RegisterPressed);
        assert!(page.error.contains("at least 3"));
    }

    #[test]
    fn requires_a_token() {
        let mut page = create_home_page();

        for token in ["", "abc", "../account/login"] {
            let _ = page.update(App::TokenInputChanged(token.to_string()));
            let _ = page.update(App::StartPressed);
            assert!(page.thread.is_none());
        }

        for _ in 0..MAX_LOGS * 2 {
            let _ = page.update(App::StartPressed);
        }
        assert_eq!(page.logs.len(), MAX_LOGS);
    }

    // The messages can't be sent, but it still has to
    // start and stop without freezing the UI
    #[test]
    fn start_and_stop() {
        let mut page = create_home_page();
        let _ = page.update(App::TokenInputChanged("a".repeat(64)));

        for _ in 0..2 {
            let started = Instant::now();
            let _ = page.update(App::StartPressed);
            assert!(page.thread.is_some());
            let _ = page.update(App::StopPressed);
            assert!(started.elapsed() < Duration::from_secs(1));

            wait_until_stopped(&mut page);
            remove_saved_zips(&page);

            let logs: String = page.logs.join("\n");
            assert!(logs.contains("could not be sent"), "{logs}");
            assert!(logs.ends_with("Anti-cheat stopped"), "{logs}");
        }
    }
}
