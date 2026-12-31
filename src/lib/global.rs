// The get_unix_time() function is used to quickly
// and cleanly get the time since the unix epoch.
pub fn get_unix_time() -> std::time::Duration {
    return std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
}

// Get the current date and time for file names,
// which can't contain a colon on Windows
pub fn get_date_time() -> String {
    return jiff::Timestamp::now()
        .strftime("%Y-%m-%d_%H-%M-%S")
        .to_string();
}

// Get the time on the clock of the user, which is shown in the logs
pub fn get_local_time() -> String {
    return jiff::ZonedDateTime::now().strftime("%H:%M:%S").to_string();
}

// Get the date and time as an iso formatted timestamp
pub fn get_iso_timestamp() -> String {
    return jiff::Timestamp::now().to_string();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(get_date_time().len(), "2023-01-28_15-46-13".len());
        assert_eq!(get_local_time().len(), "15:46:13".len());
        let time = get_iso_timestamp();
        assert!(time.contains('T') && time.ends_with('Z'), "{time}");
    }
}
