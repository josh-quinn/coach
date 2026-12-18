//! Formats a unix time as `Fri 18 Dec 12:02` in the owner's time zone (24-hour clock).

const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `utc_offset_minutes` is the owner's offset from UTC (the `utc_offset_minutes` setting).
pub fn format(unix: i64, utc_offset_minutes: i32) -> String {
    let local = unix + i64::from(utc_offset_minutes) * 60;
    let day = local.div_euclid(86_400);
    let secs = local.rem_euclid(86_400);
    let (month, date) = month_and_date(day);
    format!(
        "{} {date:02} {} {:02}:{:02}",
        // Day 0 (1 Jan 1970) was a Thursday.
        DAYS[usize::try_from(day.rem_euclid(7)).unwrap_or(0)],
        MONTHS[month],
        secs / 3600,
        secs % 3600 / 60
    )
}

/// Month index (0 to 11) and day of month for a day count since 1970-01-01 (Hinnant's civil
/// calendar algorithm).
fn month_and_date(day: i64) -> (usize, i64) {
    let z = day + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let date = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 2 } else { mp - 10 };
    (usize::try_from(month).unwrap_or(0), date)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_day_date_month_and_a_24_hour_clock() {
        // 2026-12-18 12:02:30 UTC was a Friday.
        assert_eq!(format(1_797_595_350, 0), "Fri 18 Dec 12:02");
        assert_eq!(format(0, 0), "Thu 01 Jan 00:00");
        assert_eq!(format(1_797_595_350 + 12 * 3600, 0), "Sat 19 Dec 00:02");
    }

    #[test]
    fn the_offset_can_move_the_date_either_way() {
        assert_eq!(format(1_797_595_350, 660), "Fri 18 Dec 23:02");
        assert_eq!(format(1_797_595_350, 720), "Sat 19 Dec 00:02");
        assert_eq!(format(1_797_595_350, -780), "Thu 17 Dec 23:02");
    }

    #[test]
    fn leap_days_and_year_ends_are_right() {
        assert_eq!(format(1_709_164_800, 0), "Thu 29 Feb 00:00");
        assert_eq!(format(1_735_689_599, 0), "Tue 31 Dec 23:59");
    }
}
