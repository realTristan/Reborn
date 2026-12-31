use crate::app::{App, Page};
use iced::widget::{
    Button, Column, Row, Scrollable, TextInput, button, column, row, scrollable, text, text_input,
};
use iced::{Center, Element, Fill};

// What the user agrees to when they press start. If one
// of the checks changes, this has to be changed too
const EXPLANATION: [&str; 6] = [
    "After you press Start, the tournament host gets these every minute:",
    "- Your open programs, hardware information and a screenshot",
    "- How many times you clicked and pressed keys, how fast, and whether it looks like a macro. Which keys you press and where your mouse is are never saved or sent",
    "- Whether your hardware ids or network address look changed, or if a VPN is on",
    "Nothing is watched before you press Start or after you press Stop. Only hashes of your hardware ids are sent when you log in, to recognize this computer.",
    "A copy of everything is saved in the folder of the program. Reborn never bans anyone, the host decides.",
];

// Render the home page widget
pub fn render(page: &Page) -> Element<'_, App> {
    let running: bool = page.thread.is_some();
    let stopping: bool = match &page.thread {
        Some(thread) => thread.is_stopping(),
        None => false,
    };

    let mut col = column![
        header(page),
        token_input(page, running),
        control_buttons(running, stopping),
        text(status(page, running, stopping))
            .size(14)
            .align_x(Center),
    ];

    // Show what will be sent until the user has started it
    if !page.logs.is_empty() {
        col = col.push(logs(page));
    } else if !running {
        col = col.push(explanation());
    }
    return col.padding(30).spacing(20).align_x(Center).into();
}

// Render the header widget
fn header(page: &Page) -> Column<'_, App> {
    let name: &str = match &page.user {
        Some(user) => &user.name,
        None => "",
    };

    return column![
        text("Reborn Anti-Cheat").size(32),
        text(format!("Welcome, {name}")).size(16),
    ]
    .spacing(10)
    .align_x(Center);
}

// Render the token input widget. The token can't
// be changed while the anti-cheat is running
fn token_input(page: &Page, running: bool) -> TextInput<'_, App> {
    let input = text_input("Enter VAC token", &page.token)
        .padding(10)
        .size(16);

    if running {
        return input;
    }
    return input
        .on_input(App::TokenInputChanged)
        .on_submit(App::StartPressed);
}

// Render the start and stop buttons
fn control_buttons(running: bool, stopping: bool) -> Row<'static, App> {
    let can_start: bool = !running;
    let can_stop: bool = running && !stopping;

    return row![
        control_button("Start", App::StartPressed, can_start),
        control_button("Stop", App::StopPressed, can_stop)
    ]
    .spacing(20);
}

fn control_button(label: &str, message: App, enabled: bool) -> Button<'_, App> {
    let button = button(text(label).width(Fill).align_x(Center))
        .padding(10)
        .width(Fill);

    // A button without a message is disabled
    if !enabled {
        return button;
    }
    return button.on_press(message);
}

// What the program is doing
fn status(page: &Page, running: bool, stopping: bool) -> &'static str {
    if stopping {
        return "Stopping...";
    }

    if running && !page.is_connected {
        return "Reconnecting: the reports are kept until the server is back";
    }

    if running {
        return "Running: sending a report and a screenshot every minute";
    }
    return "Not running";
}

fn explanation() -> Column<'static, App> {
    let mut col = Column::new().spacing(8).width(Fill);

    for line in EXPLANATION {
        col = col.push(text(line).size(13));
    }
    return col;
}

// Render the logs. If they don't fit, the newest one is still shown
fn logs(page: &Page) -> Scrollable<'_, App> {
    let mut col = Column::new().spacing(5).width(Fill);

    for log in &page.logs {
        col = col.push(text(log).size(12));
    }
    return scrollable(col).anchor_bottom().spacing(5);
}
