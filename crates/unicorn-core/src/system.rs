//! Lo que sabe Unicorn de la máquina para decidir si conviene correr algo pesado (la memoria de
//! sesiones): RAM libre, alimentación y cuánto hace que la persona no usa la PC. Solo mide; las
//! decisiones están en quien lo usa. Cada sistema se mide a su manera; donde no se sabe, lo dice
//! (`None`, `Power::Unknown`) y quien decide elige lo prudente.

/// De qué se alimenta la PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "dev-pace", derive(serde::Serialize))]
pub enum Power {
    /// Enchufada, o un equipo sin batería.
    Ac,
    /// Con batería, sin cargador: el porcentaje que queda.
    Battery(u8),
    Unknown,
}

/// RAM libre en bytes; `None` donde no se sabe medir (macOS).
#[cfg(windows)]
pub fn free_ram() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: la estructura es de datos planos; ceros es un valor válido antes de llenarla
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: `status` está inicializada y su tamaño va en `dwLength`
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.ullAvailPhys)
}

#[cfg(target_os = "linux")]
pub fn free_ram() -> Option<u64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = info.lines().find(|l| l.starts_with("MemAvailable:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn free_ram() -> Option<u64> {
    None
}

// ---- alimentación ----

#[cfg(windows)]
pub fn power() -> Power {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    // SAFETY: la estructura es de datos planos; ceros es un valor válido antes de llenarla
    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: `status` vive mientras dura la llamada
    if unsafe { GetSystemPowerStatus(&mut status) } == 0 {
        return Power::Unknown;
    }
    power_from_windows(
        status.ACLineStatus,
        status.BatteryFlag,
        status.BatteryLifePercent,
    )
}

#[cfg(target_os = "linux")]
pub fn power() -> Power {
    power_from_supplies(std::path::Path::new("/sys/class/power_supply"))
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn power() -> Power {
    output_of("pmset", &["-g", "batt"]).map_or(Power::Unknown, |text| parse_pmset(&text))
}

/// `SYSTEM_POWER_STATUS` de Windows: `ACLineStatus` 1 = enchufada, 0 = sin cargador, 255 = no se
/// sabe; `BatteryFlag` 128 = sin batería; `BatteryLifePercent` 255 = no se sabe.
#[cfg_attr(not(windows), allow(dead_code))]
fn power_from_windows(ac_line: u8, battery_flag: u8, percent: u8) -> Power {
    const NO_BATTERY: u8 = 128;
    match ac_line {
        _ if battery_flag != 255 && battery_flag & NO_BATTERY != 0 => Power::Ac,
        1 => Power::Ac,
        0 if percent <= 100 => Power::Battery(percent),
        _ => Power::Unknown,
    }
}

/// `/sys/class/power_supply` de Linux: sin baterías es un equipo de escritorio; una batería
/// que se descarga es lo único que dice «sin cargador».
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn power_from_supplies(dir: &std::path::Path) -> Power {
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

/// Salida de `pmset -g batt` (macOS): la primera línea dice de dónde toma energía y la de la
/// batería trae el porcentaje (`-InternalBattery-0 (id=…)\t85%; discharging; …`).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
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

// ---- inactividad ----

/// Segundos sin teclado ni mouse en la sesión del usuario; `None` donde no se sabe.
#[cfg(windows)]
pub fn idle_seconds() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `info` está inicializada y su tamaño va en `cbSize`
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        return None;
    }
    // la tarea corre en la sesión del usuario (`InteractiveToken`), que es la que interesa; el
    // contador de milisegundos es de 32 bits y da la vuelta a los 49,7 días
    // SAFETY: sin argumentos
    let now = unsafe { GetTickCount() };
    Some(u64::from(now.wrapping_sub(info.dwTime)) / 1000)
}

/// Linux: logind, que publica si la sesión gráfica está inactiva (`IdleHint`) y desde cuándo.
/// Lo actualiza el escritorio (GNOME, KDE); uno que no lo hace deja `IdleHint=no` y Unicorn
/// nunca cree que la persona se fue, que es lo prudente.
#[cfg(target_os = "linux")]
pub fn idle_seconds() -> Option<u64> {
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

/// macOS: `HIDIdleTime` de IOHIDSystem (nanosegundos desde la última entrada); no pide permisos.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn idle_seconds() -> Option<u64> {
    let text = output_of(
        "ioreg",
        &["-c", "IOHIDSystem", "-d", "4", "-r", "-k", "HIDIdleTime"],
    )?;
    parse_ioreg(&text)
}

/// `IdleHint=yes|no` e `IdleSinceHint=<µs Unix>` de `loginctl show-session`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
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

/// La línea `"HIDIdleTime" = <ns>` de `ioreg`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_ioreg(text: &str) -> Option<u64> {
    let line = text.lines().find(|l| l.contains("\"HIDIdleTime\""))?;
    let nanos: u64 = line.split('=').nth(1)?.trim().parse().ok()?;
    Some(nanos / 1_000_000_000)
}

/// La salida de un comando del sistema, si termina bien y pronto: estas consultas son
/// instantáneas y una que se cuelga no puede trabar la corrida.
#[cfg(unix)]
fn output_of(program: &str, args: &[&str]) -> Option<String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    const LIMIT: Duration = Duration::from_secs(2);
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait().ok()? {
            Some(status) if status.success() => break,
            Some(_) => return None,
            None if started.elapsed() >= LIMIT => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
    let mut out = String::new();
    child.stdout.take()?.read_to_string(&mut out).ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_power_tells_ac_battery_and_unknown_apart() {
        assert_eq!(power_from_windows(1, 8, 100), Power::Ac);
        assert_eq!(power_from_windows(0, 2, 45), Power::Battery(45));
        // escritorio: sin batería, aunque la línea diga «no sé»
        assert_eq!(power_from_windows(255, 128, 255), Power::Ac);
        assert_eq!(power_from_windows(255, 255, 255), Power::Unknown);
        assert_eq!(power_from_windows(0, 2, 255), Power::Unknown);
    }

    #[test]
    fn linux_power_reads_the_supplies() {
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
    fn pmset_output_is_read() {
        let ac = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=4653155)\t100%; charged; 0:00 remaining present: true\n";
        let battery = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=4653155)\t85%; discharging; 4:12 remaining present: true\n";
        assert_eq!(parse_pmset(ac), Power::Ac);
        assert_eq!(parse_pmset(battery), Power::Battery(85));
        assert_eq!(parse_pmset("Now drawing from 'AC Power'\n"), Power::Ac);
        assert_eq!(parse_pmset(""), Power::Unknown);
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

    #[test]
    fn ioreg_output_is_read() {
        let text = "+-o IOHIDSystem  <class IOHIDSystem>\n    |   \"HIDIdleTime\" = 125000000000\n";
        assert_eq!(parse_ioreg(text), Some(125));
        assert_eq!(parse_ioreg("nothing"), None);
    }
}
