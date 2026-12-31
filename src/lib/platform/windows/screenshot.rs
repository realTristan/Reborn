use image::imageops;
use image::{ImageError, ImageFormat, RgbaImage};
use std::io::Cursor;
use xcap::Monitor;

// Discord only accepts files up to 10 MB, which a screenshot of a 4K monitor can go over
const MAX_SIZE: usize = 8 * 1024 * 1024;

// Capture a screenshot of the main monitor as a png image
pub fn take_screenshot() -> Result<Vec<u8>, String> {
    let monitors: Vec<Monitor> = Monitor::all().map_err(|e| e.to_string())?;

    let main: Option<&Monitor> = monitors
        .iter()
        .find(|monitor| monitor.is_primary().unwrap_or(false));
    let monitor: &Monitor = main.or(monitors.first()).ok_or("No monitors found")?;
    let image = monitor.capture_image().map_err(|e| e.to_string())?;

    return encode_png(image).map_err(|e| e.to_string());
}

// Convert the image to a png, and make it smaller until it can be sent
fn encode_png(mut image: RgbaImage) -> Result<Vec<u8>, ImageError> {
    loop {
        let mut buffer = Cursor::new(Vec::new());
        image.write_to(&mut buffer, ImageFormat::Png)?;

        let png: Vec<u8> = buffer.into_inner();
        if png.len() <= MAX_SIZE {
            return Ok(png);
        }

        let (width, height) = image.dimensions();
        image = imageops::thumbnail(&image, width / 2, height / 2);
    }
}
