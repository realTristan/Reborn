use base64::{Engine as _, engine::general_purpose};

// Convert the png image buffer to a base64 string
// which can be passed to the api as a readable image
pub fn encode_png(buf: &[u8]) -> String {
    return format!("data:image/png;base64,{}", general_purpose::STANDARD.encode(buf));
}

// Convert the json buffer to a base64 string which
// can be passed to the api as a readable file
pub fn encode_json(buf: &[u8]) -> String {
    return format!("data:application/json;base64,{}", general_purpose::STANDARD.encode(buf));
}

// Capture a screenshot of the first monitor as a png image
#[cfg(windows)]
pub fn capture_image() -> Result<Vec<u8>, String> {
    let monitors = xcap::Monitor::all().map_err(|e| e.to_string())?;
    let monitor = monitors.first().ok_or("No monitors found")?;
    let image = monitor.capture_image().map_err(|e| e.to_string())?;

    let mut buffer = std::io::Cursor::new(Vec::new());
    image.write_to(&mut buffer, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    return Ok(buffer.into_inner());
}

#[cfg(not(windows))]
pub fn capture_image() -> Result<Vec<u8>, String> {
    return Err(String::from("Screenshots are only supported on Windows"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_urls() {
        assert_eq!(encode_json(b"{}"), "data:application/json;base64,e30=");
        assert_eq!(encode_png(b"a"), "data:image/png;base64,YQ==");
    }
}
