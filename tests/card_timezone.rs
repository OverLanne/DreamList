use chrono::DateTime;
use dreamlist::app::card_fields::{display_date, parse_date};

#[test]
fn fixed_card_time_survives_process_timezone_changes() {
    if std::env::var_os("DREAMLIST_TIMEZONE_CHILD").is_some() {
        let date = DateTime::parse_from_rfc3339("2026-11-17T18:30:47-02:00").unwrap();
        assert_eq!(display_date(date), "17.11.2026 18:30 -02:00");
        assert_eq!(parse_date(&display_date(date), date).unwrap(), date);
        assert_eq!(
            date.format("%d.%m.%Y %H:%M").to_string(),
            "17.11.2026 18:30"
        );
        return;
    }
    // Separate processes avoid changing the test runner's global environment.
    for timezone in ["UTC", "Europe/Moscow", "America/Los_Angeles", "Asia/Tokyo"] {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "fixed_card_time_survives_process_timezone_changes",
            ])
            .env("DREAMLIST_TIMEZONE_CHILD", "1")
            .env("TZ", timezone)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{timezone}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
