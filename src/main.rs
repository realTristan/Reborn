#![allow(special_module_name)]
// Without this, Windows also opens a console next to the program
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod lib;
mod pages;

use app::Page;
use iced::{Font, Size, Theme, window};

const TITLE: &str = "Reborn Anti-Cheat";
const FONT: &str = "Fira Sans"; // This font is included with iced
const WINDOW_SIZE: Size = Size::new(520.0, 640.0);

// Run the pages
fn main() -> iced::Result {
    // Load the .env file if there is one
    dotenvy::dotenv().ok();

    let window = window::Settings {
        size: WINDOW_SIZE,
        min_size: Some(WINDOW_SIZE),
        ..Default::default()
    };

    return iced::application(Page::new, Page::update, Page::view)
        .title(TITLE)
        .theme(Theme::Dark)
        .default_font(Font::with_name(FONT))
        .subscription(Page::subscription)
        .window(window)
        .exit_on_close_request(false)
        .run();
}
