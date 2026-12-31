use crate::app::{App, Page};
use iced::widget::{button, center, column, text};
use iced::{Center, Element, Fill};

// Render the page that's shown while logging in. If it
// fails, show the reason and let the user try again
pub fn render(page: &Page) -> Element<'_, App> {
    let failed: bool = !page.loading && !page.error.is_empty();

    let mut col = column![text("Reborn Anti-Cheat").size(32)]
        .padding(30)
        .spacing(20)
        .width(Fill)
        .align_x(Center);

    if failed {
        let error = text(&page.error)
            .size(16)
            .align_x(Center)
            .style(text::danger);
        let try_again = button("Try again")
            .padding([10, 20])
            .on_press(App::LoginPressed);

        col = col.push(error).push(try_again);
    } else {
        col = col.push(text("Logging in...").size(16));
    }
    return center(col).into();
}
