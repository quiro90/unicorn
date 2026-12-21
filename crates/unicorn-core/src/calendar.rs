//! Fechas en UTC sin dependencias: días desde 1970-01-01 ⇄ `AAAA-MM-DD`, con el algoritmo
//! civil de Howard Hinnant (calendario gregoriano proléptico). Es lo único que necesitan las
//! estadísticas, el índice, la memoria y las celdas de Excel: un crate de fechas sería de más.

/// Segundos de un día.
pub const DAY_SECS: i64 = 86_400;

/// El día (desde 1970-01-01) de unos segundos Unix.
pub fn day_of(secs: i64) -> i64 {
    secs.div_euclid(DAY_SECS)
}

/// `AAAA-MM-DD` de un día desde 1970-01-01.
pub fn date(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `HH:MM:SS` de los segundos transcurridos en un día.
pub fn clock(secs: i64) -> String {
    let secs = secs.rem_euclid(DAY_SECS);
    format!("{:02}:{:02}:{:02}", secs / 3_600, secs / 60 % 60, secs % 60)
}

/// `AAAA-MM-DDTHH:MM:SS.mmmZ` de unos milisegundos Unix.
pub fn iso_from_millis(ms: u64) -> String {
    let secs = (ms / 1000) as i64;
    format!("{}T{}.{:03}Z", date(day_of(secs)), clock(secs), ms % 1000)
}

/// El día de una fecha `AAAA-MM-DD`, si existe (el 30 de febrero no).
pub fn parse_date(text: &str) -> Option<i64> {
    let mut parts = text.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return None;
    }
    let (y, m, d): (i64, i64, i64) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let days = days_from_civil(y, m, d);
    // un día que no existe vuelve como otro: así se rechaza sin tabla de meses
    (civil_from_days(days) == (y, m, d)).then_some(days)
}

/// Un día escrito como fecha `AAAA-MM-DD` o hacia atrás desde `today`: `Nd` días o `Nw`
/// semanas (`0d` es hoy).
pub fn parse_day(text: &str, today: i64) -> Option<i64> {
    if let Some(day) = parse_date(text) {
        return Some(day);
    }
    let unit = match text.chars().last()? {
        'd' => 1,
        'w' => 7,
        _ => return None,
    };
    let digits = &text[..text.len() - 1];
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: i64 = digits.parse().ok()?;
    Some(today - n.checked_mul(unit)?)
}

/// Año, mes y día de un día desde 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// El día desde 1970-01-01 de un año, mes y día (la inversa de [`civil_from_days`]).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip_and_reject_days_that_do_not_exist() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(day_of(1_764_633_600)), "2025-12-02");
        assert_eq!(date(-1), "1969-12-31");
        for text in ["2026-12-08", "2028-02-29", "2000-02-29", "1899-12-30"] {
            assert_eq!(date(parse_date(text).unwrap()), text);
        }
        for bad in [
            "2026-02-29",
            "2026-02-30",
            "2026-13-01",
            "2026-00-10",
            "26-12-01",
            "2026-1-01",
            "2026-12-08x",
        ] {
            assert_eq!(parse_date(bad), None, "{bad}");
        }
        assert_eq!(clock(3_661), "01:01:01");
        assert_eq!(clock(DAY_SECS + 59), "00:00:59");
    }

    #[test]
    fn a_day_is_a_date_or_days_and_weeks_back() {
        let today = parse_date("2026-12-08").unwrap();
        let day = |t: &str| parse_day(t, today).map(date);
        assert_eq!(day("2026-12-01").as_deref(), Some("2026-12-01"));
        assert_eq!(day("0d").as_deref(), Some("2026-12-08"));
        assert_eq!(day("3d").as_deref(), Some("2026-12-05"));
        assert_eq!(day("2w").as_deref(), Some("2026-11-24"));
        for bad in ["d", "-3d", "+3d", "3h", "3", "3x", "ayer", ""] {
            assert_eq!(parse_day(bad, today), None, "{bad}");
        }
    }
}
