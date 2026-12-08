//! macOS (y otros Unix): `pmset` para la alimentación e `ioreg` para la inactividad. La RAM libre
//! no se mide.
use super::Power;

#[cfg(not(any(windows, target_os = "linux")))]
pub fn free_ram() -> Option<u64> {
    None
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn power() -> Power {
    super::command::output_of("pmset", &["-g", "batt"]).map_or(Power::Unknown, |t| parse_pmset(&t))
}

/// `HIDIdleTime` de IOHIDSystem (nanosegundos desde la última entrada); no pide permisos.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn idle_seconds() -> Option<u64> {
    let text = super::command::output_of(
        "ioreg",
        &["-c", "IOHIDSystem", "-d", "4", "-r", "-k", "HIDIdleTime"],
    )?;
    parse_ioreg(&text)
}

/// Salida de `pmset -g batt`: la primera línea dice de dónde toma energía y la de la batería trae
/// el porcentaje (`-InternalBattery-0 (id=…)\t85%; discharging; …`).
fn parse_pmset(text: &str) -> Power {
    if text.contains("'AC Power'") {
        return Power::Ac;
    }
    if !text.contains("'Battery Power'") {
        return Power::Unknown;
    }
    text.split(|c: char| c.is_whitespace() || c == ';')
        .find_map(|w| w.strip_suffix('%')?.parse().ok())
        .map_or(Power::Unknown, Power::Battery)
}

/// La línea `"HIDIdleTime" = <ns>` de `ioreg`.
fn parse_ioreg(text: &str) -> Option<u64> {
    let line = text.lines().find(|l| l.contains("\"HIDIdleTime\""))?;
    let nanos: u64 = line.split('=').nth(1)?.trim().parse().ok()?;
    Some(nanos / 1_000_000_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pmset_output_is_read() {
        let ac = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=4653155)\t100%; charged; 0:00 remaining present: true\n";
        let battery = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=4653155)\t85%; discharging; 4:12 remaining present: true\n";
        assert_eq!(parse_pmset(ac), Power::Ac);
        assert_eq!(parse_pmset(battery), Power::Battery(85));
        assert_eq!(parse_pmset("Now drawing from 'AC Power'\n"), Power::Ac);
        assert_eq!(parse_pmset(""), Power::Unknown);
    }

    #[test]
    fn ioreg_output_is_read() {
        let text = "+-o IOHIDSystem  <class IOHIDSystem>\n    |   \"HIDIdleTime\" = 125000000000\n";
        assert_eq!(parse_ioreg(text), Some(125));
        assert_eq!(parse_ioreg("nothing"), None);
    }
}
