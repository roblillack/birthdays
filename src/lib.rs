//! Reads a list of birthdays, by default from `~/birthdays`.
//!
//! The file has one entry per line: year, month, day and name, separated by
//! whitespace. An unknown year is written with placeholders such as `????`,
//! `19xx` or `-`. Blank lines and lines starting with `#` are ignored.
//!
//! ```text
//! 1981 10 08 Rob Lillack
//! ???? 12 24 Jesus Christ
//! ```
//!
//! ```no_run
//! if let Some(list) = birthdays::read_birthdays()? {
//!     for birthday in &list.birthdays {
//!         println!("{birthday}");
//!     }
//! }
//! # Ok::<(), birthdays::ReadError>(())
//! ```

use chrono::{Datelike, NaiveDate};
use std::cmp::{Ordering, Reverse};
use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use thiserror::Error;

/// Why a line of the birthday file could not be parsed.
#[derive(Error, Debug)]
#[non_exhaustive]
pub enum ParseError {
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
#[non_exhaustive]
pub enum ReadError {
    #[error("Home directory not found")]
    NoHomeDir,
    #[error("Cannot read {}: {source}", path.display())]
    Io { path: PathBuf, source: io::Error },
}

const UNKNOWN_YEAR: &str = "xxxx";
/// Characters that stand for unknown digits of the year, e.g. `????`, `19xx` or `-`.
const UNKNOWN_YEAR_CHARS: &[char] = &['?', 'x', 'X', '-'];
const MIN_YEAR: u16 = 1900;
const MAX_YEAR: u16 = 2100;
const MIN_MONTH: u8 = 1;
const MAX_MONTH: u8 = 12;
/// Used to validate dates without a known year, so that February 29 is accepted.
const ANY_LEAP_YEAR: i32 = 2000;

/// A single entry of the birthday list. Always holds a valid date.
///
/// Sorts chronologically within the year. On the same day the youngest person
/// comes first, and entries without a known year come last.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Birthday {
    month: u8,
    day: u8,
    year: Option<u16>,
    name: String,
}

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

/// Parses a line like `1981 10 08 Rob Lillack`.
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
    /// The month, from 1 to 12.
    #[must_use]
    pub fn month(&self) -> u8 {
        self.month
    }

    /// The day of the month, starting at 1.
    #[must_use]
    pub fn day(&self) -> u8 {
        self.day
    }

    /// The year of birth, if known.
    #[must_use]
    pub fn year(&self) -> Option<u16> {
        self.year
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The age this person turns in `year`, if the birth year is known and
    /// not after `year`.
    #[must_use]
    pub fn age_in(&self, year: i32) -> Option<i32> {
        let birth_year = i32::from(self.year?);
        (birth_year <= year).then(|| year - birth_year)
    }

    /// Whether the birthday falls on the month and day of `date`.
    #[must_use]
    pub fn is_on(&self, date: NaiveDate) -> bool {
        u32::from(self.month) == date.month() && u32::from(self.day) == date.day()
    }

    /// Like `Display`, plus the age the person turns in `year` if known.
    #[must_use]
    pub fn format_for_year(&self, year: i32) -> String {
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

/// A line of the birthday file that could not be parsed.
#[derive(Error, Debug)]
#[error("line {line_number}: {error}")]
pub struct InvalidLine {
    /// The line number, starting at 1.
    pub line_number: usize,
    pub error: ParseError,
}

/// The parsed birthday list.
#[derive(Debug, Default)]
pub struct BirthdayList {
    /// The valid entries, sorted chronologically within the year.
    pub birthdays: Vec<Birthday>,
    /// The lines that could not be parsed, in file order.
    pub invalid_lines: Vec<InvalidLine>,
}

/// Parses one birthday per line, skipping blank lines and `#` comments.
/// Lines that fail to parse are collected instead of aborting the whole list.
///
/// ```
/// let list = birthdays::parse_birthdays("1981 10 08 Rob\n# comment\n".as_bytes())?;
/// assert_eq!(list.birthdays[0].name(), "Rob");
/// assert!(list.invalid_lines.is_empty());
/// # Ok::<(), std::io::Error>(())
/// ```
///
/// # Errors
///
/// Returns an error if reading from `reader` fails.
pub fn parse_birthdays(reader: impl BufRead) -> io::Result<BirthdayList> {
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
    list.birthdays.sort();
    Ok(list)
}

/// The default location of the birthday list, `~/birthdays`.
#[must_use]
pub fn default_path() -> Option<PathBuf> {
    home::home_dir().map(|home| home.join("birthdays"))
}

/// Reads the birthday list from `path`.
///
/// # Errors
///
/// Returns an error if the file cannot be opened or read.
pub fn read_birthdays_from(path: impl AsRef<Path>) -> Result<BirthdayList, ReadError> {
    let path = path.as_ref();
    File::open(path)
        .and_then(|file| parse_birthdays(BufReader::new(file)))
        .map_err(|source| ReadError::Io {
            path: path.to_path_buf(),
            source,
        })
}

/// Reads the birthday list from [`default_path`], or returns `None` if
/// there is no such file.
///
/// # Errors
///
/// Returns an error if the home directory is unknown, or if the file exists
/// but cannot be read.
pub fn read_birthdays() -> Result<Option<BirthdayList>, ReadError> {
    let path = default_path().ok_or(ReadError::NoHomeDir)?;
    match read_birthdays_from(&path) {
        Err(ReadError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => Ok(None),
        result => result.map(Some),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_parses() {
        let birthday: Birthday = "1990 12 31 John Doe".parse().unwrap();
        assert_eq!(birthday.month(), 12);
        assert_eq!(birthday.day(), 31);
        assert_eq!(birthday.year(), Some(1990));
        assert_eq!(birthday.name(), "John Doe");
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
        assert_eq!(birthday.month(), 12);
        assert_eq!(birthday.day(), 24);
        assert_eq!(birthday.year(), None);
        assert_eq!(birthday.name(), "Jesus Christ");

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
        let names: Vec<&str> = birthdays.iter().map(Birthday::name).collect();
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
    fn it_skips_calculating_age_for_entries_without_years() {
        let birthday: Birthday = "???? 12 24 Jesus Christ".parse().unwrap();
        assert_eq!(birthday.format_for_year(2023), "xxxx-12-24 Jesus Christ");
    }

    #[test]
    fn it_keeps_valid_lines_sorted_and_reports_invalid_ones() {
        let input =
            "# comment\n1990 12 31 John Doe\n\n1990 13 31 Bad Month\n  \n???? 12 24 Jesus Christ\n";
        let list = parse_birthdays(input.as_bytes()).unwrap();
        let names: Vec<&str> = list.birthdays.iter().map(Birthday::name).collect();
        assert_eq!(names, ["Jesus Christ", "John Doe"]);
        assert_eq!(list.invalid_lines.len(), 1);
        assert_eq!(list.invalid_lines[0].line_number, 4);
    }

    #[test]
    fn it_reads_from_a_path_and_reports_missing_files() {
        let dir = std::env::temp_dir().join(format!("birthdays-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("birthdays");
        std::fs::write(&path, "1981 10 08 Rob Lillack\n").unwrap();

        let list = read_birthdays_from(&path).unwrap();
        assert_eq!(list.birthdays.len(), 1);

        std::fs::remove_file(&path).unwrap();
        let err = read_birthdays_from(&path).unwrap_err();
        assert!(matches!(err, ReadError::Io { ref source, .. }
            if source.kind() == io::ErrorKind::NotFound));
        std::fs::remove_dir(&dir).unwrap();
    }
}
