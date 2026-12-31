use crate::{App, Page};
use iced::widget::{button, center, column, text, text_input, Button};
use iced::{Center, Element, Fill};

// Render the register page widget
pub fn render(page: &Page) -> Element<'_, App> {
    let mut col = column![
        text("Reborn Anti-Cheat").size(32),
        // Username input. Their name will be sent to the server.
        text_input("Enter username here", &page.name)
            .on_input(App::NameInputChanged)
            .on_submit(App::RegisterPressed)
            .padding(10)
            .size(16),
        // Warning message. This is shown to notify the user that the username
        // they provide is bound to their hardware and cannot be changed.
        text("The username you provide is bound to your hardware and cannot be changed.")
            .align_x(Center)
            .size(14),
    ]
    .padding(30)
    .spacing(20)
    .width(Fill)
    .align_x(Center);

    // This shows when the user provides an invalid username
    // or when the server returns an error
    if !page.error.is_empty() {
        col = col.push(text(&page.error).size(14).align_x(Center).style(text::danger));
    }
    return center(col.push(register_button(page))).into();
}

// Register button. This is used to register the user with the name
// they provided. It's disabled while waiting for the server
fn register_button(page: &Page) -> Button<'_, App> {
    return button(text("Register").width(Fill).align_x(Center))
        .on_press_maybe((!page.loading).then_some(App::RegisterPressed))
        .padding(10)
        .width(Fill);
}
