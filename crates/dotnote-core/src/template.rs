//! Filling in a note template, with the placeholders of Obsidian's Templates
//! plugin so the same template files work in both (and in Dotnote for Android):
//!
//! - `{{title}}`: the new note's title.
//! - `{{date}}` (`2026-11-26`) and `{{time}}` (`14:05`).
//! - `{{date:FORMAT}}` / `{{time:FORMAT}}` with a Moment.js format, e.g.
//!   `{{date:dddd, D MMMM YYYY}}` gives `Thursday, 26 November 2026`.
//!
//! Names are case-insensitive and may have spaces inside the braces. Anything
//! else in `{{...}}` is left as typed. Day and month names are in English.

use chrono::{Datelike, NaiveDateTime, Timelike};

const DATE_FORMAT: &str = "YYYY-MM-DD";
const TIME_FORMAT: &str = "HH:mm";

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// `template` with its placeholders filled in for a note called `title`, made at `now`.
pub fn render(template: &str, title: &str, now: NaiveDateTime) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        // Not closed: nothing more to fill in.
        let Some(end) = after.find("}}") else {
            out.push_str(&rest[start..]);
            return out;
        };
        match placeholder(&after[..end], title, now) {
            Some(text) => out.push_str(&text),
            None => out.push_str(&rest[start..start + 2 + end + 2]),
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

/// The text for the inside of `{{...}}`, or `None` if it isn't a placeholder.
fn placeholder(inner: &str, title: &str, now: NaiveDateTime) -> Option<String> {
    let (name, format) = match inner.split_once(':') {
        Some((name, format)) => (name, Some(format.trim()).filter(|f| !f.is_empty())),
        None => (inner, None),
    };
    match name.trim().to_lowercase().as_str() {
        "title" if format.is_none() => Some(title.to_string()),
        "date" => Some(format_moment(now, format.unwrap_or(DATE_FORMAT))),
        "time" => Some(format_moment(now, format.unwrap_or(TIME_FORMAT))),
        _ => None,
    }
}

/// Moment.js tokens, longest first.
const TOKENS: [&str; 20] = [
    "YYYY", "YY", "MMMM", "MMM", "MM", "M", "dddd", "ddd", "DD", "D", "HH", "H", "hh", "h", "mm",
    "m", "ss", "s", "A", "a",
];

/// `time` formatted with a Moment.js `format`. Known tokens are replaced,
/// `[text]` is literal (as in Moment), other characters are kept as typed.
pub fn format_moment(time: NaiveDateTime, format: &str) -> String {
    let mut out = String::new();
    let mut rest = format;
    while !rest.is_empty() {
        if let Some(inner) = rest.strip_prefix('[')
            && let Some(end) = inner.find(']')
        {
            out.push_str(&inner[..end]);
            rest = &inner[end + 1..];
            continue;
        }
        match TOKENS.iter().find(|token| rest.starts_with(**token)) {
            Some(token) => {
                out.push_str(&token_text(token, time));
                rest = &rest[token.len()..];
            }
            None => {
                let ch = rest.chars().next().expect("rest isn't empty");
                out.push(ch);
                rest = &rest[ch.len_utf8()..];
            }
        }
    }
    out
}

fn token_text(token: &str, time: NaiveDateTime) -> String {
    let month = MONTHS[time.month0() as usize];
    let day = DAYS[time.weekday().num_days_from_monday() as usize];
    let hour12 = match time.hour() % 12 {
        0 => 12,
        hour => hour,
    };
    match token {
        "YYYY" => format!("{:04}", time.year()),
        "YY" => format!("{:02}", time.year().rem_euclid(100)),
        "MMMM" => month.to_string(),
        "MMM" => month[..3].to_string(),
        "MM" => format!("{:02}", time.month()),
        "M" => time.month().to_string(),
        "dddd" => day.to_string(),
        "ddd" => day[..3].to_string(),
        "DD" => format!("{:02}", time.day()),
        "D" => time.day().to_string(),
        "HH" => format!("{:02}", time.hour()),
        "H" => time.hour().to_string(),
        "hh" => format!("{hour12:02}"),
        "h" => hour12.to_string(),
        "mm" => format!("{:02}", time.minute()),
        "m" => time.minute().to_string(),
        "ss" => format!("{:02}", time.second()),
        "s" => time.second().to_string(),
        "A" => if time.hour() < 12 { "AM" } else { "PM" }.to_string(),
        "a" => if time.hour() < 12 { "am" } else { "pm" }.to_string(),
        _ => token.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn thursday_afternoon() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 11, 26)
            .unwrap()
            .and_hms_opt(14, 5, 9)
            .unwrap()
    }

    #[test]
    fn fills_title_date_and_time() {
        let now = thursday_afternoon();
        assert_eq!(
            render("# {{title}}\n{{date}} {{time}}", "2026-11-26", now),
            "# 2026-11-26\n2026-11-26 14:05"
        );
    }

    #[test]
    fn names_ignore_case_and_inner_spaces() {
        let now = thursday_afternoon();
        assert_eq!(render("{{ DATE }}|{{Title }}", "T", now), "2026-11-26|T");
    }

    #[test]
    fn moment_formats() {
        let now = thursday_afternoon();
        assert_eq!(
            render("{{date:dddd, D MMMM YYYY}}", "t", now),
            "Thursday, 26 November 2026"
        );
        assert_eq!(render("{{time:h:mm A}}", "t", now), "2:05 PM");
        assert_eq!(
            render("{{date:[Week of] ddd MMM D}}", "t", now),
            "Week of Thu Nov 26"
        );
        assert_eq!(render("{{date:YY/M/D}}", "t", now), "26/11/26");
    }

    #[test]
    fn midnight_and_noon_use_twelve_on_the_12_hour_clock() {
        let day = NaiveDate::from_ymd_opt(2026, 1, 2).unwrap();
        assert_eq!(
            format_moment(day.and_hms_opt(0, 0, 0).unwrap(), "h A"),
            "12 AM"
        );
        assert_eq!(
            format_moment(day.and_hms_opt(12, 30, 0).unwrap(), "hh:mm a"),
            "12:30 pm"
        );
    }

    #[test]
    fn unknown_or_unclosed_placeholders_stay_as_typed() {
        let now = thursday_afternoon();
        assert_eq!(
            render("{{foo}} {{title:x}} {{date", "T", now),
            "{{foo}} {{title:x}} {{date"
        );
        assert_eq!(
            render("no braces, 日本語 🙂", "T", now),
            "no braces, 日本語 🙂"
        );
    }
}
