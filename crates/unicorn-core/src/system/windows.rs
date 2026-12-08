//! Windows: Win32 (`GlobalMemoryStatusEx`, `GetSystemPowerStatus`, `GetLastInputInfo`).
use super::Power;

/// RAM libre en bytes.
#[cfg(windows)]
pub fn free_ram() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: la estructura es de datos planos; ceros es un valor válido antes de llenarla
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: `status` está inicializada y su tamaño va en `dwLength`
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.ullAvailPhys)
}

#[cfg(windows)]
pub fn power() -> Power {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    // SAFETY: la estructura es de datos planos; ceros es un valor válido antes de llenarla
    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: `status` vive mientras dura la llamada
    if unsafe { GetSystemPowerStatus(&mut status) } == 0 {
        return Power::Unknown;
    }
    power_from(
        status.ACLineStatus,
        status.BatteryFlag,
        status.BatteryLifePercent,
    )
}

/// Segundos sin teclado ni mouse. La tarea corre en la sesión del usuario (`InteractiveToken`),
/// que es la que interesa.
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
    // SAFETY: sin argumentos
    let now = unsafe { GetTickCount() };
    // el contador de milisegundos es de 32 bits y da la vuelta a los 49,7 días
    Some(u64::from(now.wrapping_sub(info.dwTime)) / 1000)
}

/// `SYSTEM_POWER_STATUS`: `ACLineStatus` 1 = enchufada, 0 = sin cargador, 255 = no se sabe;
/// `BatteryFlag` 128 = sin batería; `BatteryLifePercent` 255 = no se sabe.
fn power_from(ac_line: u8, battery_flag: u8, percent: u8) -> Power {
    const NO_BATTERY: u8 = 128;
    match ac_line {
        _ if battery_flag != 255 && battery_flag & NO_BATTERY != 0 => Power::Ac,
        1 => Power::Ac,
        0 if percent <= 100 => Power::Battery(percent),
        _ => Power::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_tells_ac_battery_and_unknown_apart() {
        assert_eq!(power_from(1, 8, 100), Power::Ac);
        assert_eq!(power_from(0, 2, 45), Power::Battery(45));
        // escritorio: sin batería, aunque la línea diga «no sé»
        assert_eq!(power_from(255, 128, 255), Power::Ac);
        assert_eq!(power_from(255, 255, 255), Power::Unknown);
        assert_eq!(power_from(0, 2, 255), Power::Unknown);
    }
}
