use crate::{App, Page};
use iced::widget::{button, column, text};
use iced::{Center, Element, Fill};

// Render the page that's shown while logging in. If it
// fails, show the reason and let the user try again
pub fn render(page: &Page) -> Element<'_, App> {
    let mut col = column![
        text("Reborn Anti-Cheat").size(32),
    ]
    .padding(30)
    .spacing(20)
    .width(Fill)
    .align_x(Center);

    if page.loading || page.error.is_empty() {
        col = col.push(text("Logging in...").size(16));
    } else {
        col = col.push(text(&page.error).size(16).align_x(Center).style(text::danger));
        col = col.push(button("Try again").padding([10, 20]).on_press(App::LoginPressed));
    }
    return iced::widget::center(col).into();
}
