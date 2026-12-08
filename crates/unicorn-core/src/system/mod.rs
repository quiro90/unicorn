//! Lo que sabe Unicorn de la máquina para decidir si conviene correr algo pesado (la memoria de
//! sesiones): RAM libre, alimentación y cuánto hace que la persona no usa la PC. Solo mide; las
//! decisiones están en quien lo usa. Cada sistema se mide a su manera, en su archivo; donde no se
//! sabe, lo dice (`None`, `Power::Unknown`) y quien decide elige lo prudente.
//!
//! Los módulos de cada sistema también se compilan en los tests de los otros: sus lectores de
//! formato son puros y se prueban en cualquier sistema.

#[cfg(unix)]
mod command;
#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(any(not(any(windows, target_os = "linux")), test))]
mod macos;
#[cfg(any(windows, test))]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::{free_ram, idle_seconds, power};
#[cfg(not(any(windows, target_os = "linux")))]
pub use macos::{free_ram, idle_seconds, power};
#[cfg(windows)]
pub use windows::{free_ram, idle_seconds, power};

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
