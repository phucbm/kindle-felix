//! Days and hours in the Kindle's own time zone, without a library: the zone comes from `date +%z`.
#[derive(Clone, Copy)]
pub struct Zone(pub i64);

impl Zone {
    /// "+0700"
    pub fn parse(s: &str) -> Zone {
        let n: i64 = s.trim_start_matches(['+', '-']).parse().unwrap_or(0);
        let seconds = n / 100 * 3600 + n % 100 * 60;
        Zone(if s.starts_with('-') { -seconds } else { seconds })
    }
    pub fn day(&self, unix: i64) -> i64 { (unix + self.0).div_euclid(86400) }
    pub fn hour(&self, unix: i64) -> i64 { (unix + self.0).rem_euclid(86400) / 3600 }
    /// The day of reading: it ends at five in the morning, not at midnight.
    pub fn reading_day(&self, unix: i64) -> i64 { self.day(unix - 5 * 3600) }
    pub fn start(&self, day: i64) -> i64 { day * 86400 - self.0 }
}

/// Year, month (1 to 12) and day of a day number, and back.
pub fn date(day: i64) -> (i64, u32, u32) {
    let z = day + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m as u32, (doy - (153 * mp + 2) / 5 + 1) as u32)
}
pub fn number(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) as i64 + 2) / 5 + d as i64 - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}
/// "2026-12-28"
pub fn parse(s: &str) -> Option<i64> {
    let mut p = s.split('-');
    let (y, m, d) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?);
    let n = number(y, m, d);
    (date(n) == (y, m, d)).then_some(n)
}
pub fn text(day: i64) -> String {
    let (y, m, d) = date(day);
    format!("{y:04}-{m:02}-{d:02}")
}
pub const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
/// 0 is Monday.
pub fn weekday(day: i64) -> usize { (day + 3).rem_euclid(7) as usize }
pub const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn days() {
        for d in [-1, 0, 11016, 20815, 20816, 22000, 40000] { let (y, m, n) = date(d); assert_eq!(number(y, m, n), d) }
        assert_eq!(text(parse("2028-02-29").unwrap()), "2028-02-29");
        assert!(parse("2027-02-29").is_none() && parse("x").is_none());
        assert_eq!(WEEKDAYS[weekday(parse("2026-12-29").unwrap())], "Tuesday");
        let z = Zone::parse("+0700");
        assert_eq!(z.0, 25200);
        assert_eq!(Zone::parse("-0330").0, -12600);
        // Half past midnight belongs to the evening before.
        let t = z.start(parse("2026-12-29").unwrap()) + 1800;
        assert_eq!((text(z.day(t)), text(z.reading_day(t)), z.hour(t)), ("2026-12-29".into(), "2026-12-28".into(), 0));
    }
}
