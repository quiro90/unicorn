//! Linux: `/proc/meminfo`, `/sys/class/power_supply` y logind (`loginctl`).
use std::path::Path;

use super::Power;

/// RAM libre en bytes (`MemAvailable`).
#[cfg(target_os = "linux")]
pub fn free_ram() -> Option<u64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = info.lines().find(|l| l.starts_with("MemAvailable:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

#[cfg(target_os = "linux")]
pub fn power() -> Power {
    power_from_supplies(Path::new("/sys/class/power_supply"))
}

/// Segundos de inactividad que publica logind para la sesión gráfica del usuario (`IdleHint`).
/// Lo actualiza el escritorio (GNOME, KDE); uno que no lo hace deja `IdleHint=no` y Unicorn nunca
/// cree que la persona se fue, que es lo prudente.
#[cfg(target_os = "linux")]
pub fn idle_seconds() -> Option<u64> {
    use super::command::output_of;
    // SAFETY: sin argumentos ni efectos
    let uid = unsafe { libc::getuid() }.to_string();
    let session = output_of("loginctl", &["show-user", &uid, "-p", "Display", "--value"])?;
    let session = session.trim();
    if session.is_empty() {
        return None;
    }
    let text = output_of(
        "loginctl",
        &[
            "show-session",
            session,
            "-p",
            "IdleHint",
            "-p",
            "IdleSinceHint",
        ],
    )?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_micros() as u64;
    parse_loginctl(&text, now)
}

/// Sin baterías es un equipo de escritorio; una batería que se descarga es lo único que dice
/// «sin cargador».
fn power_from_supplies(dir: &Path) -> Power {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Power::Unknown;
    };
    for entry in entries.filter_map(Result::ok) {
        let read = |f: &str| std::fs::read_to_string(entry.path().join(f)).ok();
        if read("type").is_some_and(|t| t.trim() == "Battery")
            && read("status").is_some_and(|s| s.trim() == "Discharging")
        {
            return read("capacity")
                .and_then(|c| c.trim().parse().ok())
                .map_or(Power::Unknown, Power::Battery);
        }
    }
    Power::Ac
}

/// `IdleHint=yes|no` e `IdleSinceHint=<µs Unix>` de `loginctl show-session`.
fn parse_loginctl(text: &str, now_micros: u64) -> Option<u64> {
    let value = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            .map(str::trim)
    };
    match value("IdleHint")? {
        "no" => Some(0),
        "yes" => {
            let since: u64 = value("IdleSinceHint")?.parse().ok()?;
            (since > 0).then(|| now_micros.saturating_sub(since) / 1_000_000)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_reads_the_supplies() {
        let tmp = crate::test_util::TempPath::new("power-supply");
        let supply = |name: &str, files: &[(&str, &str)]| {
            let dir = tmp.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            for (f, v) in files {
                std::fs::write(dir.join(f), v).unwrap();
            }
        };
        assert_eq!(power_from_supplies(&tmp.join("falta")), Power::Unknown);
        std::fs::create_dir_all(tmp.join("x")).unwrap();
        // escritorio: ninguna batería
        assert_eq!(power_from_supplies(&tmp.join("x")), Power::Ac);
        supply("AC", &[("type", "Mains\n"), ("online", "1\n")]);
        supply(
            "BAT0",
            &[
                ("type", "Battery\n"),
                ("status", "Charging\n"),
                ("capacity", "40\n"),
            ],
        );
        assert_eq!(power_from_supplies(&tmp), Power::Ac);
        std::fs::write(tmp.join("BAT0").join("status"), "Discharging\n").unwrap();
        assert_eq!(power_from_supplies(&tmp), Power::Battery(40));
    }

    #[test]
    fn loginctl_output_is_read() {
        let now = 1_000_000_000_000_000;
        assert_eq!(
            parse_loginctl("IdleHint=no\nIdleSinceHint=0\n", now),
            Some(0)
        );
        let idle = format!("IdleHint=yes\nIdleSinceHint={}\n", now - 700_000_000);
        assert_eq!(parse_loginctl(&idle, now), Some(700));
        assert_eq!(parse_loginctl("IdleHint=yes\nIdleSinceHint=0\n", now), None);
        assert_eq!(parse_loginctl("", now), None);
    }
}
