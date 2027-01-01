//! Small civil-date helpers shared by the French school connectors.
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Date {
    pub fn today() -> Self {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or(0);
        Self::from_days(seconds.div_euclid(86_400))
    }

    fn days(self) -> i64 {
        let mut year = self.year as i64;
        let month = self.month as i64;
        let day = self.day as i64;
        year -= i64::from(month <= 2);
        let era = year.div_euclid(400);
        let yoe = year - era * 400;
        let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let mut year = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = mp + if mp < 10 { 3 } else { -9 };
        year += i64::from(month <= 2);
        Self {
            year: year as i32,
            month: month as u32,
            day: day as u32,
        }
    }

    pub fn add_days(self, days: i64) -> Self {
        Self::from_days(self.days() + days)
    }

    pub fn diff_days(self, other: Self) -> i64 {
        self.days() - other.days()
    }

    pub fn parse_iso(value: &str) -> Result<Self, String> {
        let mut parts = value.trim().split('-');
        let (Some(year), Some(month), Some(day), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err("Use a date in YYYY-MM-DD format.".into());
        };
        let date = Self {
            year: year
                .parse()
                .map_err(|_| "Use a date in YYYY-MM-DD format.".to_string())?,
            month: month
                .parse()
                .map_err(|_| "Use a date in YYYY-MM-DD format.".to_string())?,
            day: day
                .parse()
                .map_err(|_| "Use a date in YYYY-MM-DD format.".to_string())?,
        };
        if date.month == 0 || date.month > 12 || date.day == 0 || date.day > 31 {
            return Err("Use a valid date in YYYY-MM-DD format.".into());
        }
        Ok(date)
    }

    pub fn parse_fr(value: &str) -> Option<Self> {
        let value = value.trim().split_whitespace().next()?;
        let mut parts = value.split('/');
        let date = Self {
            day: parts.next()?.parse().ok()?,
            month: parts.next()?.parse().ok()?,
            year: parts.next()?.parse().ok()?,
        };
        if parts.next().is_some()
            || date.month == 0
            || date.month > 12
            || date.day == 0
            || date.day > 31
        {
            return None;
        }
        Some(date)
    }

    pub fn format_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    #[allow(dead_code)]
    pub fn format_fr(self) -> String {
        format!("{:02}/{:02}/{:04}", self.day, self.month, self.year)
    }

    #[allow(dead_code)]
    pub fn format_fr_time(self) -> String {
        format!("{}/{:02}/{:04} 00:00:00", self.day, self.month, self.year)
    }
}

pub(crate) fn range(
    args: &serde_json::Value,
    default_days: i64,
    max_days: i64,
) -> Result<(Date, Date), String> {
    let today = Date::today();
    let from = match args.get("from").and_then(serde_json::Value::as_str) {
        Some(value) => Date::parse_iso(value)?,
        None => today,
    };
    let to = match args.get("to").and_then(serde_json::Value::as_str) {
        Some(value) => Date::parse_iso(value)?,
        None => from.add_days(default_days),
    };
    if to < from {
        return Err("The end date must be on or after the start date.".into());
    }
    if to.diff_days(from) > max_days {
        return Err(format!("Keep the date range within {max_days} days."));
    }
    Ok((from, to))
}
