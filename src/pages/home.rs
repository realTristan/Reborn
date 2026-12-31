use crate::app::{App, Page};
use iced::widget::{Button, Column, Row, TextInput, button, column, row, text, text_input};
use iced::{Center, Element, Fill};

// Render the home page widget
pub fn render(page: &Page) -> Element<'_, App> {
    let running: bool = page.thread.is_some();
    let stopping: bool = match &page.thread {
        Some(thread) => thread.is_stopping(),
        None => false,
    };

    let col = column![
        header(page),
        token_input(page, running),
        control_buttons(running, stopping),
        text(status(running, stopping)).size(14).align_x(Center),
        logs(page)
    ];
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
    let input = text_input("Enter vac token here", &page.token)
        .padding(10)
        .size(16);

    if running {
        return input;
    }
    return input.on_input(App::TokenInputChanged);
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
fn status(running: bool, stopping: bool) -> &'static str {
    if stopping {
        return "Stopping...";
    }

    if running {
        return "Running: sending your open programs and a screenshot every minute";
    }
    return "Not running";
}

// Render the logs
fn logs(page: &Page) -> Column<'_, App> {
    let mut col = Column::new().spacing(5).width(Fill);

    for log in &page.logs {
        col = col.push(text(log).size(12));
    }
    return col;
}
