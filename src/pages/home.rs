use crate::{App, Page};
use iced::widget::{button, column, row, text, text_input, Button, Column, TextInput};
use iced::{Center, Element, Fill};

// Render the home page widget
pub fn render(page: &Page) -> Element<'_, App> {
    let running: bool = page.thread.is_some();
    let stopping: bool = page.thread.as_ref().is_some_and(|thread| thread.is_stopping());

    // Create the main column
    let col = column![
        header(page),
        // Token Input
        token_input(page, running),
        // Start and Stop buttons
        row![
            control_button("Start", (!running).then_some(App::StartPressed)),
            control_button("Stop", (running && !stopping).then_some(App::StopPressed))
        ]
        .spacing(20),
        // What the program is doing
        text(match (running, stopping) {
            (false, _) => "Not running",
            (true, false) => "Running: sending your open programs and a screenshot every minute",
            (true, true) => "Stopping...",
        }).size(14).align_x(Center),
        logs(page)
    ];
    return col.padding(30).spacing(20).align_x(Center).into();
}

// Render the header widget
fn header(page: &Page) -> Column<'_, App> {
    let name: &str = page.user.as_ref().map_or("", |user| &user.name);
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
    return text_input("Enter vac token here", &page.token)
        .on_input_maybe((!running).then_some(App::TokenInputChanged))
        .padding(10)
        .size(16);
}

// The start and stop buttons. They're disabled if there's no message
fn control_button(label: &str, message: Option<App>) -> Button<'_, App> {
    return button(text(label).width(Fill).align_x(Center))
        .on_press_maybe(message)
        .padding(10)
        .width(Fill);
}

// Render the logs
fn logs(page: &Page) -> Column<'_, App> {
    return page.logs.iter()
        .fold(Column::new(), |col, log| col.push(text(log).size(12)))
        .spacing(5)
        .width(Fill);
}
