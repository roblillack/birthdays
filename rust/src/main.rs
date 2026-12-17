use chrono::{Datelike, Local, NaiveDate};
use std::cmp::{Ordering, Reverse};
use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader, IsTerminal};
use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;
use thiserror::Error;

/// Why a line of the birthday file could not be parsed.
#[derive(Error, Debug)]
enum ParseError {
    #[error("Missing year")]
    MissingYear,
    #[error("Invalid year: {0}")]
    InvalidYear(String),
    #[error("Missing month")]
    MissingMonth,
    #[error("Invalid month: {0}")]
    InvalidMonth(String),
    #[error("Month must be between {MIN_MONTH} and {MAX_MONTH}, got: {0}")]
    MonthOutOfRange(u8),
    #[error("Missing day")]
    MissingDay,
    #[error("Invalid day: {0}")]
    InvalidDay(String),
    #[error("No such date: {0}")]
    NoSuchDate(String),
    #[error("Missing name")]
    MissingName,
}

/// Why the birthday file could not be read.
#[derive(Error, Debug)]
enum ReadError {
    #[error("Home directory not found")]
    NoHomeDir,
    #[error("Cannot read {}: {source}", path.display())]
    Io { path: PathBuf, source: io::Error },
}

const TODAY_MARKER: &str = "*** TODAY ***";
const UNKNOWN_YEAR: &str = "xxxx";
/// Characters that stand for unknown digits of the year, e.g. `????`, `19xx` or `-`.
const UNKNOWN_YEAR_CHARS: &[char] = &['?', 'x', 'X', '-'];
const MIN_YEAR: u16 = 1900;
const MAX_YEAR: u16 = 2100;
const MIN_MONTH: u8 = 1;
const MAX_MONTH: u8 = 12;
/// Used to validate dates without a known year, so that February 29 is accepted.
const ANY_LEAP_YEAR: i32 = 2000;

#[derive(Debug, PartialEq, Eq)]
struct Birthday {
    month: u8,
    day: u8,
    year: Option<u16>,
    name: String,
}

/// Chronological within the year. On the same day the youngest person comes
/// first, and entries without a known year come last.
impl Ord for Birthday {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.month, self.day, Reverse(self.year), &self.name).cmp(&(
            other.month,
            other.day,
            Reverse(other.year),
            &other.name,
        ))
    }
}

impl PartialOrd for Birthday {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn format_year(year: Option<u16>) -> String {
    match year {
        Some(year) => format!("{year:04}"),
        None => UNKNOWN_YEAR.to_string(),
    }
}

/// Parses a four-digit year, or a placeholder like `????` or `19xx` for an
/// unknown year. Anything else is an error rather than silently unknown.
fn parse_year(s: &str) -> Result<Option<u16>, ParseError> {
    let invalid = || ParseError::InvalidYear(s.to_string());
    if s.chars().all(|c| c.is_ascii_digit()) {
        match s.parse::<u16>() {
            Ok(year) if (MIN_YEAR..=MAX_YEAR).contains(&year) => Ok(Some(year)),
            _ => Err(invalid()),
        }
    } else if s
        .chars()
        .all(|c| c.is_ascii_digit() || UNKNOWN_YEAR_CHARS.contains(&c))
    {
        Ok(None)
    } else {
        Err(invalid())
    }
}

impl FromStr for Birthday {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut iter = s.split_ascii_whitespace();

        let year_str = iter.next().ok_or(ParseError::MissingYear)?;
        let year = parse_year(year_str)?;

        let month_str = iter.next().ok_or(ParseError::MissingMonth)?;
        let month = month_str
            .parse::<u8>()
            .map_err(|_| ParseError::InvalidMonth(month_str.to_string()))?;

        if !(MIN_MONTH..=MAX_MONTH).contains(&month) {
            return Err(ParseError::MonthOutOfRange(month));
        }

        let day_str = iter.next().ok_or(ParseError::MissingDay)?;
        let day = day_str
            .parse::<u8>()
            .map_err(|_| ParseError::InvalidDay(day_str.to_string()))?;

        let validation_year = year.map_or(ANY_LEAP_YEAR, i32::from);
        if NaiveDate::from_ymd_opt(validation_year, month.into(), day.into()).is_none() {
            return Err(ParseError::NoSuchDate(format!(
                "{}-{month:02}-{day:02}",
                format_year(year)
            )));
        }

        let name: String = iter.collect::<Vec<_>>().join(" ");
        if name.is_empty() {
            return Err(ParseError::MissingName);
        }

        Ok(Birthday {
            month,
            day,
            year,
            name,
        })
    }
}

impl Birthday {
    /// The age this person turns in `year`, if the birth year is known and
    /// not after `year`.
    fn age_in(&self, year: i32) -> Option<i32> {
        let birth_year = i32::from(self.year?);
        (birth_year <= year).then(|| year - birth_year)
    }

    /// Whether the birthday falls on the month and day of `date`.
    fn is_on(&self, date: NaiveDate) -> bool {
        u32::from(self.month) == date.month() && u32::from(self.day) == date.day()
    }

    /// Like `Display`, plus the age the person turns in `year` if known.
    fn format_for_year(&self, year: i32) -> String {
        match self.age_in(year) {
            Some(age) => format!("{self} ({age})"),
            None => self.to_string(),
        }
    }
}

/// Formats as `YYYY-MM-DD Name`, with `xxxx` for an unknown year.
impl fmt::Display for Birthday {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}-{:02}-{:02} {}",
            format_year(self.year),
            self.month,
            self.day,
            self.name
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_parses() {
        let birthday: Birthday = "1990 12 31 John Doe".parse().unwrap();
        assert_eq!(birthday.month, 12);
        assert_eq!(birthday.day, 31);
        assert_eq!(birthday.year, Some(1990));
        assert_eq!(birthday.name, "John Doe");
    }

    #[test]
    fn it_handles_parse_errors_gracefully() {
        assert!("1990 sh 31 John Doe".parse::<Birthday>().is_err());
        assert!("1990 13 31 John Doe".parse::<Birthday>().is_err());
        assert!("1990 01 32 John Doe".parse::<Birthday>().is_err());
        assert!("1990 01 01".parse::<Birthday>().is_err());
        assert!("1990 01 00 John Doe".parse::<Birthday>().is_err());
    }

    #[test]
    fn it_rejects_nonexistent_dates() {
        assert!("1990 02 31 John Doe".parse::<Birthday>().is_err());
        assert!("1990 04 31 John Doe".parse::<Birthday>().is_err());
        assert!("1990 02 29 John Doe".parse::<Birthday>().is_err());
        assert!("1992 02 29 John Doe".parse::<Birthday>().is_ok());
        assert!("???? 02 29 John Doe".parse::<Birthday>().is_ok());
    }

    #[test]
    fn it_parses_entries_without_year() {
        let birthday: Birthday = "???? 12 24 Jesus Christ".parse().unwrap();
        assert_eq!(birthday.month, 12);
        assert_eq!(birthday.day, 24);
        assert_eq!(birthday.year, None);
        assert_eq!(birthday.name, "Jesus Christ");

        assert!("19xx 10 08 Rob Lillack".parse::<Birthday>().is_ok());
        assert!("- 10 08 Rob Lillack".parse::<Birthday>().is_ok());
        assert!("xxxx 10 08 Rob Lillack".parse::<Birthday>().is_ok());
    }

    #[test]
    fn it_rejects_malformed_years() {
        assert!("19S1 10 08 Typo".parse::<Birthday>().is_err());
        assert!("99999 10 08 Too Large".parse::<Birthday>().is_err());
        assert!("1850 10 08 Too Early".parse::<Birthday>().is_err());
        assert!("John 10 08 Doe".parse::<Birthday>().is_err());
    }

    #[test]
    fn it_displays_without_age() {
        let birthday: Birthday = "1981 10 08 Rob Lillack".parse().unwrap();
        assert_eq!(birthday.to_string(), "1981-10-08 Rob Lillack");
    }

    #[test]
    fn it_calculates_age() {
        let birthday: Birthday = "1981 10 08 Rob Lillack".parse().unwrap();
        assert_eq!(
            birthday.format_for_year(2023),
            "1981-10-08 Rob Lillack (42)"
        );
    }

    #[test]
    fn it_sorts_same_day_youngest_first_and_unknown_years_last() {
        let mut birthdays: Vec<Birthday> = [
            "???? 12 24 Unknown",
            "1980 12 24 Older",
            "1990 12 24 Younger",
            "2000 01 01 January",
        ]
        .iter()
        .map(|line| line.parse().unwrap())
        .collect();
        birthdays.sort();
        let names: Vec<&str> = birthdays.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["January", "Younger", "Older", "Unknown"]);
    }

    #[test]
    fn it_skips_age_for_birth_years_in_the_future() {
        let birthday: Birthday = "2030 12 20 Future Baby".parse().unwrap();
        assert_eq!(birthday.age_in(2030), Some(0));
        assert_eq!(birthday.age_in(2026), None);
        assert_eq!(birthday.format_for_year(2026), "2030-12-20 Future Baby");
    }

    #[test]
    fn it_keeps_valid_lines_and_reports_invalid_ones() {
        let input =
            "# comment\n1990 12 31 John Doe\n\n1990 13 31 Bad Month\n  \n???? 12 24 Jesus Christ\n";
        let list = parse_birthdays(input.as_bytes()).unwrap();
        let names: Vec<&str> = list.birthdays.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["John Doe", "Jesus Christ"]);
        assert_eq!(list.invalid_lines.len(), 1);
        assert_eq!(list.invalid_lines[0].line_number, 4);
    }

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

    #[test]
    fn it_skips_calculating_age_for_entries_without_years() {
        let birthday: Birthday = "???? 12 24 Jesus Christ".parse().unwrap();
        assert_eq!(birthday.format_for_year(2023), "xxxx-12-24 Jesus Christ");
    }
}

/// A line of the birthday file that could not be parsed.
#[derive(Error, Debug)]
#[error("line {line_number}: {error}")]
struct InvalidLine {
    line_number: usize,
    error: ParseError,
}

#[derive(Debug, Default)]
struct BirthdayList {
    birthdays: Vec<Birthday>,
    invalid_lines: Vec<InvalidLine>,
}

/// Parses one birthday per line, skipping blank lines and `#` comments.
/// Lines that fail to parse are collected instead of aborting the whole list.
fn parse_birthdays(reader: impl BufRead) -> io::Result<BirthdayList> {
    let mut list = BirthdayList::default();
    for (index, line) in reader.lines().enumerate() {
        let line = line?;
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match line.parse() {
            Ok(birthday) => list.birthdays.push(birthday),
            Err(error) => list.invalid_lines.push(InvalidLine {
                line_number: index + 1,
                error,
            }),
        }
    }
    Ok(list)
}

fn read_birthdays() -> Result<BirthdayList, ReadError> {
    let path = home::home_dir()
        .ok_or(ReadError::NoHomeDir)?
        .join("birthdays");

    File::open(&path)
        .and_then(|file| parse_birthdays(BufReader::new(file)))
        .map_err(|source| ReadError::Io { path, source })
}

enum Row<'a> {
    Today,
    Birthday(&'a Birthday),
}

const ROWS_BEFORE_TODAY: usize = 3;
const ROWS_AFTER_TODAY: usize = 6;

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
    let mut birthdays = match read_birthdays() {
        Ok(list) => {
            for invalid in &list.invalid_lines {
                eprintln!("Skipping invalid entry in birthday file, {invalid}");
                exit_code = ExitCode::FAILURE;
            }
            list.birthdays
        }
        Err(e) => {
            eprintln!("Error reading birthdays: {e}");
            exit_code = ExitCode::FAILURE;
            Vec::new()
        }
    };

    let now = Local::now().naive_local().date();
    let style = Style::for_stdout();
    birthdays.sort();

    // Today's birthdays are listed right after the marker.
    let pos = birthdays
        .partition_point(|b| (u32::from(b.month), u32::from(b.day)) < (now.month(), now.day()));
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
