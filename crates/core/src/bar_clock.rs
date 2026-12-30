//! The status island has its own clock. Calendar entries and weather stay at minute precision.
use crate::date::{minutes, Date};
use crate::i18n::{date_month, month_short, weekday, weekday_short};
use std::fmt::Write;

/// Walk runs of identical letters. A backslash quotes the next character, including a token.
fn parts(mut pattern: &str) -> impl Iterator<Item = (&str, bool)> {
    std::iter::from_fn(move || {
        let first = pattern.chars().next()?;
        let escaped = first == '\\' && pattern.len() > 1;
        let len = if escaped {
            pattern = &pattern[1..];
            pattern.chars().next()?.len_utf8()
        } else {
            pattern.find(|c| c != first).unwrap_or(pattern.len())
        };
        let (part, rest) = pattern.split_at(len);
        pattern = rest;
        Some((part, escaped))
    })
}

/// Reject multiline or unreasonably long patterns from pasted text and hand-edited settings.
pub fn pattern(input: &str) -> &str {
    let s = input.trim();
    if s.chars().nth(64).is_some() || s.chars().any(char::is_control) {
        ""
    } else {
        s
    }
}

pub fn shows_seconds(format: &str, seconds: bool) -> bool {
    if format.is_empty() {
        seconds
    } else {
        parts(format).any(|(part, escaped)| !escaped && matches!(part, "s" | "ss"))
    }
}

/// A custom pattern replaces both the short date and the time. An empty one leaves the date
/// to the view, where it has its own colour.
pub fn display(now: i64, h24: bool, seconds: bool, format: &str) -> String {
    let min = minutes(now);
    let (hour, minute, second) = (min / 60, min % 60, now.rem_euclid(60));
    let hour12 = (hour + 11) % 12 + 1;
    let period = if hour < 12 { "AM" } else { "PM" };
    if format.is_empty() {
        return match (seconds, h24) {
            (false, _) => crate::date::clock(min, h24),
            (true, true) => format!("{hour}:{minute:02}:{second:02}"),
            (true, false) => format!("{hour12}:{minute:02}:{second:02} {period}"),
        };
    }
    let day = Date::of(now);
    let mut out = String::with_capacity(format.len() + 16);
    for (part, escaped) in parts(format) {
        if escaped {
            out.push_str(part);
            continue;
        }
        // T-Clock uses m for the month and n for the minute.
        match part {
            "dddd" => out.push_str(weekday(day.weekday())),
            "ddd" => out.push_str(weekday_short(day.weekday())),
            "mmmm" => out.push_str(date_month(day.m)),
            "mmm" => out.push_str(month_short(day.m)),
            "tt" => out.push_str(period),
            "yyyy" => write!(out, "{:04}", day.y).unwrap(),
            "yy" => write!(out, "{:02}", day.y.rem_euclid(100)).unwrap(),
            _ => {
                let n = match part {
                    "d" | "dd" => day.d as i64,
                    "m" | "mm" => day.m as i64,
                    "H" | "HH" => hour,
                    "h" | "hh" => hour12,
                    "n" | "nn" => minute,
                    "s" | "ss" => second,
                    _ => {
                        out.push_str(part);
                        continue;
                    }
                };
                write!(out, "{n:0width$}", width = part.len()).unwrap();
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_clocks_keep_their_hour_convention() {
        for h24 in [true, false] {
            for m in 0..1440 {
                assert_eq!(display(m * 60 + 17, h24, false, ""), crate::date::clock(m, h24));
            }
        }
        assert_eq!(display(0, true, true, ""), "0:00:00");
        assert_eq!(display(0, false, true, ""), "12:00:00 AM");
        assert_eq!(display(43209, false, true, ""), "12:00:09 PM");
        assert_eq!(display(86399, true, true, ""), "23:59:59");
    }

    #[test]
    fn only_the_visible_format_requests_seconds() {
        assert!(shows_seconds("", true));
        assert!(!shows_seconds("", false));
        assert!(shows_seconds("HH:nn:ss", false));
        assert!(shows_seconds("s", false));
        assert!(!shows_seconds(r"HH:nn \s sss", true));
        assert_eq!(display(5, true, true, r"HH:nn \s"), "00:00 s");
    }

    #[test]
    fn local_midnight_and_leap_days() {
        let t = Date::new(2024, 3, 1).at(0);
        let f = |t| display(t, false, false, "yyyy-mm-dd • HH:nn:ss | h:nn tt");
        assert_eq!(f(t - 1), "2024-02-29 • 23:59:59 | 11:59 PM");
        assert_eq!(f(t), "2024-03-01 • 00:00:00 | 12:00 AM");
        assert_eq!(display(t + 3723, true, false, "d/m/yy hh:n:s"), "1/3/24 01:2:3");
    }

    #[test]
    fn safe_single_line_patterns() {
        assert_eq!(pattern("  HH:nn  "), "HH:nn");
        assert_eq!(pattern("HH\nnn"), "");
        assert_eq!(pattern(&"🕒".repeat(65)), "");
        assert_eq!(display(0, true, false, "🕒 HH:nn"), "🕒 00:00");
    }
}
