//! Quién pregunta: la identidad del agente que corre a Unicorn, para que la memoria corta
//! distinga dos sesiones en el mismo proyecto.
//!
//! Primero, la variable de sesión que exporta el agente. Si no hay, el proceso del agente: el
//! primer ancestro que no es un shell, un envoltorio ni el propio Unicorn. Cada comando corre en
//! un shell nuevo, pero el agente vive toda la sesión; su PID con la hora de inicio no se repite
//! mientras vive (la hora evita confundir un PID reutilizado).

/// Variables de sesión comprobadas. Los agentes que no exportan ninguna (Codex, por ejemplo) se
/// reconocen por su proceso.
const SESSION_VARS: &[&str] = &["CLAUDE_CODE_SESSION_ID"];

/// Procesos intermedios entre el agente y Unicorn: shells, envoltorios y el mismo Unicorn (el
/// hook o una reescritura). Nombres en minúsculas y sin `.exe`.
const SKIP: &[&str] = &[
    "bash",
    "sh",
    "dash",
    "zsh",
    "fish",
    "ksh",
    "pwsh",
    "powershell",
    "cmd",
    "env",
    "timeout",
    "nohup",
    "sudo",
    "doas",
    "conhost",
    "git-bash",
    "unicorn",
];

/// Saltos como máximo: un árbol más profundo es raro y no vale seguir subiendo.
const MAX_HOPS: usize = 16;

/// Lo que se sabe de un proceso para subir por el árbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proc {
    pub parent: u32,
    pub name: String,
    /// Hora de inicio en la unidad del sistema (solo se compara). Hace falta solo la del agente:
    /// si Windows niega leerla en un shell intermedio (uno elevado, por ejemplo), se sigue subiendo.
    pub start: Option<u64>,
}

/// La identidad del agente que corre este proceso; `None` si no se puede saber.
pub fn identity() -> Option<String> {
    from_env(|name| std::env::var(name).ok()).or_else(|| {
        let tree = os::Tree::load()?;
        agent_process(std::process::id(), |pid| tree.get(pid))
    })
}

/// Nombre corto del asistente que corre este proceso (sin PID ni id de sesión); `None` si no se
/// identifica.
pub fn name() -> Option<String> {
    name_from_env(|var| std::env::var(var).ok()).or_else(|| {
        let tree = os::Tree::load()?;
        agent_name(std::process::id(), |pid| tree.get(pid))
    })
}

fn name_from_env(var: impl Fn(&str) -> Option<String>) -> Option<String> {
    SESSION_VARS.iter().find_map(|name| {
        let value = var(name)?;
        if value.trim().is_empty() {
            return None;
        }
        Some(match *name {
            "CLAUDE_CODE_SESSION_ID" => "claude".to_owned(),
            other => other.to_lowercase(),
        })
    })
}

fn agent_name(start: u32, info: impl Fn(u32) -> Option<Proc>) -> Option<String> {
    let mut seen = vec![start];
    let mut pid = info(start)?.parent;
    for _ in 0..MAX_HOPS {
        if pid == 0 || seen.contains(&pid) {
            return None;
        }
        seen.push(pid);
        let proc = info(pid)?;
        if !SKIP.contains(&proc.name.as_str()) {
            return Some(proc.name);
        }
        pid = proc.parent;
    }
    None
}

/// `env:<VARIABLE>:<valor>` de la primera variable de sesión con valor.
fn from_env(var: impl Fn(&str) -> Option<String>) -> Option<String> {
    SESSION_VARS.iter().find_map(|name| {
        let value = var(name)?;
        let value = value.trim();
        (!value.is_empty()).then(|| format!("env:{name}:{value}"))
    })
}

/// `proc:<nombre>:<pid>:<inicio>` del primer ancestro de `start` que no está en [`SKIP`].
fn agent_process(start: u32, info: impl Fn(u32) -> Option<Proc>) -> Option<String> {
    let mut seen = vec![start];
    let mut pid = info(start)?.parent;
    for _ in 0..MAX_HOPS {
        if pid == 0 || seen.contains(&pid) {
            return None;
        }
        seen.push(pid);
        let proc = info(pid)?;
        if !SKIP.contains(&proc.name.as_str()) {
            let start = proc.start?;
            return Some(format!("proc:{}:{pid}:{start}", proc.name));
        }
        pid = proc.parent;
    }
    None
}

/// `Node.EXE` → `node`: los nombres se comparan sin mayúsculas ni extensión.
fn normalized(name: &str) -> String {
    let lower = name.trim().to_lowercase();
    lower
        .strip_suffix(".exe")
        .map_or_else(|| lower.clone(), str::to_owned)
}

#[cfg(windows)]
mod os {
    use std::collections::HashMap;

    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    use super::Proc;

    /// Una foto de los procesos: Windows no da el padre de un proceso suelto.
    pub struct Tree(HashMap<u32, (u32, String)>);

    impl Tree {
        pub fn load() -> Option<Self> {
            let mut map = HashMap::new();
            // SAFETY: la foto se recorre con una entrada inicializada con su tamaño y se cierra
            // al final; ningún puntero sale de este bloque.
            unsafe {
                let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
                if snap == INVALID_HANDLE_VALUE {
                    return None;
                }
                let mut entry: PROCESSENTRY32W = std::mem::zeroed();
                entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
                let mut ok = Process32FirstW(snap, &mut entry) != 0;
                while ok {
                    let len = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                    map.insert(
                        entry.th32ProcessID,
                        (entry.th32ParentProcessID, super::normalized(&name)),
                    );
                    ok = Process32NextW(snap, &mut entry) != 0;
                }
                CloseHandle(snap);
            }
            Some(Tree(map))
        }

        pub fn get(&self, pid: u32) -> Option<Proc> {
            let (parent, name) = self.0.get(&pid)?.clone();
            Some(Proc {
                parent,
                name,
                start: start_time(pid),
            })
        }
    }

    /// Hora de creación del proceso (FILETIME como entero).
    fn start_time(pid: u32) -> Option<u64> {
        // SAFETY: el handle se abre solo para consultar y se cierra siempre.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let zero = FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            };
            let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
            let ok = GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user);
            CloseHandle(handle);
            (ok != 0).then(|| {
                (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime)
            })
        }
    }
}

#[cfg(target_os = "linux")]
mod os {
    use super::Proc;

    /// Linux da cada proceso por separado en `/proc`: no hace falta foto.
    pub struct Tree;

    impl Tree {
        pub fn load() -> Option<Self> {
            Some(Tree)
        }

        pub fn get(&self, pid: u32) -> Option<Proc> {
            let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
            parse_stat(&stat)
        }
    }

    /// `pid (comm) estado ppid … starttime`: `comm` puede tener espacios y paréntesis, así que
    /// los campos se cuentan desde el último `)`. `starttime` es el campo 22.
    pub fn parse_stat(stat: &str) -> Option<Proc> {
        let open = stat.find('(')?;
        let close = stat.rfind(')')?;
        let name = super::normalized(stat.get(open + 1..close)?);
        let fields: Vec<&str> = stat.get(close + 1..)?.split_whitespace().collect();
        // tras `)`: estado (3), ppid (4) … starttime (22)
        Some(Proc {
            parent: fields.get(1)?.parse().ok()?,
            name,
            start: Some(fields.get(19)?.parse().ok()?),
        })
    }
}

#[cfg(target_os = "macos")]
mod os {
    use super::Proc;

    pub struct Tree;

    impl Tree {
        pub fn load() -> Option<Self> {
            Some(Tree)
        }

        pub fn get(&self, pid: u32) -> Option<Proc> {
            let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
            // SAFETY: `info` tiene el tamaño que se le pasa a `proc_pidinfo`.
            let info = unsafe {
                let mut info: libc::proc_bsdinfo = std::mem::zeroed();
                let read = libc::proc_pidinfo(
                    pid as libc::c_int,
                    libc::PROC_PIDTBSDINFO,
                    0,
                    (&mut info as *mut libc::proc_bsdinfo).cast(),
                    size,
                );
                if read != size {
                    return None;
                }
                info
            };
            let comm: Vec<u8> = info
                .pbi_comm
                .iter()
                .take_while(|&&c| c != 0)
                .map(|&c| c as u8)
                .collect();
            Some(Proc {
                parent: info.pbi_ppid,
                name: super::normalized(&String::from_utf8_lossy(&comm)),
                start: Some(info.pbi_start_tvsec),
            })
        }
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod os {
    use super::Proc;

    /// Sin forma conocida de subir por el árbol: la clave queda solo con el proyecto.
    pub struct Tree;

    impl Tree {
        pub fn load() -> Option<Self> {
            None
        }

        pub fn get(&self, _pid: u32) -> Option<Proc> {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn tree(procs: &[(u32, u32, &str, u64)]) -> HashMap<u32, Proc> {
        procs
            .iter()
            .map(|&(pid, parent, name, start)| {
                (
                    pid,
                    Proc {
                        parent,
                        name: name.to_owned(),
                        start: Some(start),
                    },
                )
            })
            .collect()
    }

    #[test]
    fn the_session_variable_wins_and_an_empty_one_is_ignored() {
        let env = |v: &str| (v == "CLAUDE_CODE_SESSION_ID").then(|| "abc".to_owned());
        assert_eq!(
            from_env(env).as_deref(),
            Some("env:CLAUDE_CODE_SESSION_ID:abc")
        );
        assert_eq!(from_env(|_| Some("  ".to_owned())), None);
        assert_eq!(from_env(|_| None), None);
    }

    #[test]
    fn short_name_uses_session_var_or_ancestor_process() {
        let env = |v: &str| (v == "CLAUDE_CODE_SESSION_ID").then(|| "abc".to_owned());
        assert_eq!(name_from_env(env).as_deref(), Some("claude"));
        assert_eq!(name_from_env(|_| Some("  ".to_owned())), None);
        let t = tree(&[
            (30, 20, "unicorn", 3),
            (20, 10, "pwsh", 2),
            (10, 1, "codex", 1),
        ]);
        assert_eq!(
            agent_name(30, |p| t.get(&p).cloned()).as_deref(),
            Some("codex")
        );
    }

    #[test]
    fn climbs_past_shells_and_unicorn_to_the_agent() {
        let t = tree(&[
            (50, 40, "unicorn", 5),
            (40, 30, "unicorn", 4),
            (30, 20, "pwsh", 3),
            (20, 10, "bash", 2),
            (10, 1, "claude", 1),
        ]);
        let id = agent_process(50, |pid| t.get(&pid).cloned());
        assert_eq!(id.as_deref(), Some("proc:claude:10:1"));
    }

    #[test]
    fn a_shell_without_a_readable_start_is_climbed_past_but_the_agent_needs_one() {
        let mut t = tree(&[(5, 4, "unicorn", 1), (4, 3, "pwsh", 2), (3, 1, "claude", 3)]);
        t.get_mut(&4).unwrap().start = None;
        assert_eq!(
            agent_process(5, |p| t.get(&p).cloned()).as_deref(),
            Some("proc:claude:3:3")
        );
        t.get_mut(&3).unwrap().start = None;
        assert_eq!(agent_process(5, |p| t.get(&p).cloned()), None);
    }

    #[test]
    fn a_reused_pid_with_another_start_is_another_agent() {
        let a = tree(&[(5, 4, "unicorn", 1), (4, 1, "codex", 100)]);
        let b = tree(&[(5, 4, "unicorn", 1), (4, 1, "codex", 200)]);
        assert_ne!(
            agent_process(5, |p| a.get(&p).cloned()),
            agent_process(5, |p| b.get(&p).cloned())
        );
    }

    #[test]
    fn cycles_dead_ends_and_deep_chains_give_nothing() {
        let cycle = tree(&[(3, 2, "unicorn", 0), (2, 1, "bash", 0), (1, 2, "sh", 0)]);
        assert_eq!(agent_process(3, |p| cycle.get(&p).cloned()), None);
        let dead_end = tree(&[(3, 2, "unicorn", 0), (2, 9, "bash", 0)]);
        assert_eq!(agent_process(3, |p| dead_end.get(&p).cloned()), None);
        let deep: HashMap<u32, Proc> = (1..=40)
            .map(|pid| {
                (
                    pid,
                    Proc {
                        parent: pid + 1,
                        name: "sh".to_owned(),
                        start: Some(0),
                    },
                )
            })
            .collect();
        assert_eq!(agent_process(1, |p| deep.get(&p).cloned()), None);
    }

    #[test]
    fn names_are_compared_without_case_or_exe() {
        assert_eq!(normalized("PowerShell.EXE"), "powershell");
        assert_eq!(normalized("node"), "node");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn reads_proc_stat_with_spaces_in_the_name() {
        let stat = "42 (my (odd) name) S 7 42 42 0 -1 4194560 1 0 0 0 0 0 0 0 20 0 1 0 9876 1 1";
        let p = os::parse_stat(stat).unwrap();
        assert_eq!(p.parent, 7);
        assert_eq!(p.name, "my (odd) name");
        assert_eq!(p.start, Some(9876));
    }

    /// El proceso real: siempre hay algún ancestro (el que corre los tests). No compara nombres
    /// porque depende de quién corre `cargo test`.
    #[test]
    fn the_real_tree_finds_an_ancestor() {
        if let Some(tree) = os::Tree::load() {
            assert!(tree.get(std::process::id()).is_some());
        }
    }
}
