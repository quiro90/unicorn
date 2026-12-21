//! Las formas de solo lectura de `unzip`, `zipinfo`, `tar` y `7z`, traducidas al listado o la
//! lectura de la ruta virtual (`find backup.zip`, `cat backup.zip/a.rs`). Los agentes las usan
//! por costumbre para mirar un comprimido; así responde Unicorn sin extraer nada. Cualquier otra
//! forma (extraer, crear, agregar) no se traduce y corre tal cual.

/// El comando equivalente, o `None` si no es una forma de solo lectura conocida.
pub fn translate(argv: &[String]) -> Option<Vec<String>> {
    let (first, rest) = argv.split_first()?;
    let name = first.to_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    match name {
        "unzip" => unzip(rest),
        "zipinfo" => zipinfo(rest),
        "tar" | "bsdtar" | "gtar" => tar(rest),
        "7z" | "7za" | "7zz" => seven_z(rest),
        _ => None,
    }
}

fn list(archive: &str) -> Vec<String> {
    vec!["find".into(), archive.into()]
}

fn read(archive: &str, members: &[&String]) -> Option<Vec<String>> {
    if members.is_empty() {
        return None;
    }
    let paths = members.iter().map(|m| {
        format!(
            "{}/{}",
            archive.trim_end_matches('/'),
            m.trim_start_matches("./")
        )
    });
    Some(std::iter::once("cat".to_owned()).chain(paths).collect())
}

/// `unzip -l X`, `unzip -v X`, `unzip -Z1 X` (listar) y `unzip -p X m…`, `unzip -c X m…`
/// (imprimir). `-q` no cambia nada.
fn unzip(args: &[String]) -> Option<Vec<String>> {
    let (mut listing, mut printing) = (false, false);
    let mut positional = vec![];
    for a in args {
        match a.as_str() {
            "-l" | "-v" | "-Z" | "-Z1" | "-1" => listing = true,
            "-p" | "-c" => printing = true,
            "-q" | "-qq" => {}
            a if a.starts_with('-') => return None,
            _ => positional.push(a),
        }
    }
    let (archive, members) = positional.split_first()?;
    match (listing, printing) {
        (true, false) => Some(list(archive)),
        (false, true) => read(archive, members),
        _ => None,
    }
}

/// `zipinfo [-1] X`.
fn zipinfo(args: &[String]) -> Option<Vec<String>> {
    let positional: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    let flags_ok = args
        .iter()
        .filter(|a| a.starts_with('-'))
        .all(|a| matches!(a.as_str(), "-1" | "-l" | "-s" | "-m"));
    match (flags_ok, positional.as_slice()) {
        (true, [archive]) => Some(list(archive)),
        _ => None,
    }
}

/// `tar -tf X` (listar) y `tar -xOf X m…` (imprimir a la salida), en sus formas agrupadas
/// (`tzf`, `-xzOf`), separadas o largas (`--list --file=X`). `z` y `v` no cambian nada; bzip2,
/// xz y el resto no se traducen.
fn tar(args: &[String]) -> Option<Vec<String>> {
    let mut flags = String::new();
    let mut archive: Option<String> = None;
    let mut positional: Vec<&String> = vec![];
    let mut wants_file = false;
    for (i, a) in args.iter().enumerate() {
        if wants_file {
            archive = Some(a.clone());
            wants_file = false;
            continue;
        }
        if let Some(long) = a.strip_prefix("--") {
            match long.split_once('=') {
                Some(("file", f)) => archive = Some(f.to_owned()),
                None if long == "file" => wants_file = true,
                None if long == "list" => flags.push('t'),
                None if matches!(long, "extract" | "get") => flags.push('x'),
                None if long == "to-stdout" => flags.push('O'),
                None if matches!(long, "gzip" | "verbose") => {}
                _ => return None,
            }
            continue;
        }
        // el primer argumento puede ir sin guion (`tar tzf x.tgz`)
        let bundle = a.strip_prefix('-').or((i == 0).then_some(a.as_str()));
        match bundle {
            Some(b) if !b.is_empty() && b.chars().all(|c| c.is_ascii_alphabetic()) => {
                flags.push_str(b);
                wants_file |= b.ends_with('f');
            }
            _ => positional.push(a),
        }
    }
    if flags.chars().any(|c| !"txOfzv".contains(c)) {
        return None;
    }
    let archive = archive.or_else(|| {
        let f = positional.first()?;
        Some((*f).clone())
    })?;
    let members: Vec<&String> = positional.into_iter().filter(|p| **p != archive).collect();
    match (
        flags.contains('t'),
        flags.contains('x'),
        flags.contains('O'),
    ) {
        (true, false, false) => Some(list(&archive)),
        (false, true, true) => read(&archive, &members),
        _ => None,
    }
}

/// `7z l X`.
fn seven_z(args: &[String]) -> Option<Vec<String>> {
    match args {
        [cmd, archive] if cmd == "l" => Some(list(archive)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::translate;

    fn t(line: &str) -> Option<String> {
        let argv: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        translate(&argv).map(|v| v.join(" "))
    }

    #[test]
    fn read_only_forms_become_a_listing_or_a_read() {
        assert_eq!(t("unzip -l b.zip").as_deref(), Some("find b.zip"));
        assert_eq!(t("unzip -qq -Z1 b.zip").as_deref(), Some("find b.zip"));
        assert_eq!(t("zipinfo -1 b.zip").as_deref(), Some("find b.zip"));
        assert_eq!(
            t("unzip -p b.zip src/a.rs docs/x.md").as_deref(),
            Some("cat b.zip/src/a.rs b.zip/docs/x.md")
        );
        assert_eq!(t("tar -tzf l.tgz").as_deref(), Some("find l.tgz"));
        assert_eq!(t("tar tvf l.tar").as_deref(), Some("find l.tar"));
        assert_eq!(t("tar --list --file=l.tar").as_deref(), Some("find l.tar"));
        assert_eq!(t("tar -t -f l.tar").as_deref(), Some("find l.tar"));
        assert_eq!(
            t("tar -xzOf l.tgz ./app.log").as_deref(),
            Some("cat l.tgz/app.log")
        );
        assert_eq!(t("tar xOf l.tar a.txt").as_deref(), Some("cat l.tar/a.txt"));
        assert_eq!(t("7z l p.7z").as_deref(), Some("find p.7z"));
    }

    #[test]
    fn everything_else_runs_as_is() {
        for line in [
            "unzip b.zip",
            "unzip -o b.zip -d out",
            "unzip -p b.zip",
            "tar -xzf l.tgz",
            "tar -czf l.tgz src",
            "tar -tjf l.tbz",
            "tar -xf l.tar a.txt",
            "7z x p.7z",
            "zipinfo",
            "rg x",
        ] {
            assert_eq!(t(line), None, "{line}");
        }
    }
}
