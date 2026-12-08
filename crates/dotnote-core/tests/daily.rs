//! Daily notes on real folders.

use std::fs;

use chrono::NaiveDate;
use dotnote_core::daily::{DailySettings, open_or_create, read_template};
use dotnote_core::recent_vaults::RecentVaults;

fn day(hour: u32) -> chrono::NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 11, 26)
        .unwrap()
        .and_hms_opt(hour, 5, 0)
        .unwrap()
}

#[test]
fn creates_the_note_and_its_folders_then_reopens_it() {
    let vault = tempfile::tempdir().unwrap();
    let settings = DailySettings {
        folder: "Journal/Daily".into(),
        template: None,
    };

    let (path, created) = open_or_create(vault.path(), &settings, day(9), None).unwrap();
    assert!(created);
    assert_eq!(
        path,
        vault
            .path()
            .join("Journal")
            .join("Daily")
            .join("2026-11-26.md")
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "# 2026-11-26\n\n");

    fs::write(&path, "my own text").unwrap();
    let (again, created) = open_or_create(vault.path(), &settings, day(18), None).unwrap();
    assert!(!created, "an existing note is opened, not replaced");
    assert_eq!(again, path);
    assert_eq!(fs::read_to_string(&path).unwrap(), "my own text");
}

#[test]
fn a_template_is_filled_in_and_a_locked_twin_is_reused() {
    let vault = tempfile::tempdir().unwrap();
    fs::create_dir(vault.path().join("Templates")).unwrap();
    fs::write(
        vault.path().join("Templates").join("Daily.md"),
        "# {{date:dddd}}\r\nat {{time}}\r\n",
    )
    .unwrap();
    let settings = DailySettings {
        folder: String::new(),
        template: Some("Templates/Daily.md".into()),
    };
    let text = read_template(vault.path(), &settings).unwrap();
    let (path, _) = open_or_create(vault.path(), &settings, day(14), Some(&text)).unwrap();
    assert_eq!(
        path,
        vault.path().join("2026-11-26.md"),
        "empty folder: vault root"
    );
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "# Thursday\r\nat 14:05\r\n"
    );

    // Only the locked note exists: that one is the day's note.
    fs::rename(&path, vault.path().join("2026-11-26.md.age")).unwrap();
    let (locked, created) = open_or_create(vault.path(), &settings, day(14), None).unwrap();
    assert!(!created);
    assert_eq!(locked, vault.path().join("2026-11-26.md.age"));
}

#[test]
fn unusable_templates_and_folders_fall_back() {
    let vault = tempfile::tempdir().unwrap();
    let settings = DailySettings {
        folder: "a:b".into(),
        template: Some("../outside.md".into()),
    };
    assert_eq!(
        read_template(vault.path(), &settings),
        None,
        "a template can't leave the vault"
    );
    let missing = DailySettings {
        template: Some("Nope.md".into()),
        ..DailySettings::default()
    };
    assert_eq!(read_template(vault.path(), &missing), None);

    let (path, _) = open_or_create(vault.path(), &settings, day(9), None).unwrap();
    assert_eq!(
        path,
        vault.path().join("Daily").join("2026-11-26.md"),
        "bad folder: the default"
    );
}

#[test]
fn daily_settings_are_kept_per_vault_and_survive_json() {
    let vault = std::path::Path::new("/vaults/notes");
    let mut recent = RecentVaults::default();
    assert_eq!(recent.daily(vault), DailySettings::default());

    let custom = DailySettings {
        folder: "Log".into(),
        template: Some("T.md".into()),
    };
    recent.set_daily(vault, custom.clone());
    let json = serde_json::to_string(&recent).unwrap();
    let back: RecentVaults = serde_json::from_str(&json).unwrap();
    assert_eq!(back.daily(vault), custom);
    assert_eq!(
        back.daily(std::path::Path::new("/vaults/other")),
        DailySettings::default()
    );

    // A list saved before this setting existed still loads.
    let old: RecentVaults = serde_json::from_str(r#"[{"path":"/v"}]"#).unwrap();
    assert_eq!(
        old.daily(std::path::Path::new("/v")),
        DailySettings::default()
    );
}
