use birthdays::Birthday;
use chrono::{Datelike, Local, NaiveDate};
use std::io::{self, IsTerminal};
use std::process::ExitCode;

const TODAY_MARKER: &str = "*** TODAY ***";
const ROWS_BEFORE_TODAY: usize = 3;
const ROWS_AFTER_TODAY: usize = 6;

enum Row<'a> {
    Today,
    Birthday(&'a Birthday),
}

/// The rows to show around `today_index` in a list of `len` rows, wrapping
/// around the year end. Yields `(row index, year offset)`, where the offset
/// is -1 for rows shown as last year's and 1 for next year's. Short lists
/// show each row at most once on either side of today.
fn visible_rows(len: usize, today_index: usize) -> impl Iterator<Item = (usize, i32)> {
    let before = ROWS_BEFORE_TODAY.min(len - 1);
    let after = ROWS_AFTER_TODAY.min(len - 1);
    (0..=before + after).map(move |offset| {
        // Shifted by `len` so that rows from last year don't go negative.
        let i = today_index + len - before + offset;
        let year_offset = match i / len {
            0 => -1,
            1 => 0,
            _ => 1,
        };
        (i % len, year_offset)
    })
}

/// ANSI escape sequences, empty when the output is not a terminal.
struct Style {
    highlight: &'static str,
    bold: &'static str,
    reset: &'static str,
}

impl Style {
    fn for_stdout() -> Self {
        if io::stdout().is_terminal() {
            Style {
                highlight: "\x1b[7m",
                bold: "\x1b[1m",
                reset: "\x1b[m",
            }
        } else {
            Style {
                highlight: "",
                bold: "",
                reset: "",
            }
        }
    }
}

fn format_today_marker(today: NaiveDate, style: &Style) -> String {
    format!(
        "{}{} {}{TODAY_MARKER}{}",
        style.highlight,
        today.format("%Y-%m-%d"),
        style.bold,
        style.reset
    )
}

/// Prints the birthday list around today. Problems with the birthday file
/// are reported on stderr and make the exit status non-zero, but the list is
/// still shown as far as possible.
fn main() -> ExitCode {
    let mut exit_code = ExitCode::SUCCESS;
    let birthdays = match birthdays::read_birthdays() {
        Ok(Some(list)) => {
            for invalid in &list.invalid_lines {
                eprintln!("Skipping invalid entry in birthday file, {invalid}");
                exit_code = ExitCode::FAILURE;
            }
            list.birthdays
        }
        Ok(None) => {
            if let Some(path) = birthdays::default_path() {
                eprintln!("No birthday file found at {}", path.display());
            }
            exit_code = ExitCode::FAILURE;
            Vec::new()
        }
        Err(e) => {
            eprintln!("Error reading birthdays: {e}");
            exit_code = ExitCode::FAILURE;
            Vec::new()
        }
    };

    let now = Local::now().date_naive();
    let style = Style::for_stdout();

    // Today's birthdays are listed right after the marker.
    let pos = birthdays
        .partition_point(|b| (u32::from(b.month()), u32::from(b.day())) < (now.month(), now.day()));
    let mut rows: Vec<Row> = birthdays.iter().map(Row::Birthday).collect();
    rows.insert(pos, Row::Today);

    for (n, (idx, year_offset)) in visible_rows(rows.len(), pos).enumerate() {
        if idx == 0 && n > 0 {
            println!("----------");
        }
        let year = now.year() + year_offset;
        match rows[idx] {
            Row::Today => println!("{}", format_today_marker(now, &style)),
            Row::Birthday(birthday) => {
                let line = birthday.format_for_year(year);
                if year == now.year() && birthday.is_on(now) {
                    println!("{}{line}{}", style.highlight, style.reset);
                } else {
                    println!("{line}");
                }
            }
        }
    }

    exit_code
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(len: usize, today_index: usize) -> Vec<(usize, i32)> {
        visible_rows(len, today_index).collect()
    }

    #[test]
    fn it_shows_three_rows_before_and_six_after_today() {
        assert_eq!(window(20, 10), (7..=16).map(|i| (i, 0)).collect::<Vec<_>>());
    }

    #[test]
    fn it_wraps_around_the_year_end() {
        assert_eq!(
            window(20, 1),
            [
                (18, -1),
                (19, -1),
                (0, 0),
                (1, 0),
                (2, 0),
                (3, 0),
                (4, 0),
                (5, 0),
                (6, 0),
                (7, 0)
            ]
        );
        assert_eq!(
            window(20, 18),
            [
                (15, 0),
                (16, 0),
                (17, 0),
                (18, 0),
                (19, 0),
                (0, 1),
                (1, 1),
                (2, 1),
                (3, 1),
                (4, 1)
            ]
        );
    }

    #[test]
    fn it_handles_short_lists() {
        assert_eq!(window(1, 0), [(0, 0)]);
        assert_eq!(window(3, 1), [(2, -1), (0, 0), (1, 0), (2, 0), (0, 1)]);
    }
}
