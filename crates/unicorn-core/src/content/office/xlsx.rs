//! Excel: hojas en el orden del libro, valores ya calculados (no las fórmulas). Excel guarda las
//! fechas como un número de días; el formato de la celda (en los estilos) dice si es una fecha,
//! y entonces sale como `2026-12-06`, `2026-12-06 14:30` o `14:30`.
use anyhow::{Result, bail};

use super::xml::{self, Ev};
use super::{MAX_COLS, Md, Package, Sheets, resolve, targets};

pub(super) fn convert(pkg: &mut Package, md: &mut Md) -> Result<String> {
    let Some(workbook) = pkg.part("xl/workbook.xml")? else {
        bail!("not an Excel workbook");
    };
    let sheets = sheet_list(&workbook)?;
    let dates = Dates {
        styles: match pkg.part("xl/styles.xml")? {
            Some(x) => date_styles(&x)?,
            None => vec![],
        },
        epoch_1904: date1904(&workbook)?,
    };
    let rels = targets(pkg, "xl/_rels/workbook.xml.rels")?;
    let shared = match pkg.part("xl/sharedStrings.xml")? {
        Some(x) => shared_strings(&x)?,
        None => vec![],
    };
    let mut out = Sheets::new(md);
    for (name, rid) in sheets {
        let Some(target) = rels.get(&rid) else {
            continue;
        };
        if let Some(xml) = pkg.part(&resolve("xl", target))? {
            out.sheet(&name, rows(&xml, &shared, &dates)?);
        }
    }
    Ok(out.summary())
}

/// Nombre e id de relación de cada hoja, en orden.
fn sheet_list(xml: &str) -> Result<Vec<(String, String)>> {
    let mut sheets = vec![];
    xml::walk(xml, |ev| {
        if let Ev::Open("sheet", e) = ev {
            sheets.push((
                xml::attr(e, "name").unwrap_or_default(),
                xml::attr(e, "r:id").unwrap_or_default(),
            ));
        }
    })?;
    Ok(sheets)
}

/// El libro cuenta los días desde 1904 (`workbookPr date1904`, libros viejos de Mac).
fn date1904(workbook: &str) -> Result<bool> {
    let mut on = false;
    xml::walk(workbook, |ev| {
        if let Ev::Open("workbookPr", e) = ev {
            on = matches!(xml::attr(e, "date1904").as_deref(), Some("1" | "true"));
        }
    })?;
    Ok(on)
}

/// Por cada estilo de celda (`cellXfs`, en el orden que usa el atributo `s`), si su formato
/// numérico es de fecha u hora.
fn date_styles(xml: &str) -> Result<Vec<bool>> {
    let mut custom: Vec<(String, bool)> = vec![];
    let mut styles = vec![];
    let mut in_cell_xfs = false;
    xml::walk(xml, |ev| match ev {
        Ev::Open("numFmt", e) => custom.push((
            xml::attr(e, "numFmtId").unwrap_or_default(),
            is_date_code(&xml::attr(e, "formatCode").unwrap_or_default()),
        )),
        Ev::Open("cellXfs", _) => in_cell_xfs = true,
        Ev::Close("cellXfs") => in_cell_xfs = false,
        Ev::Open("xf", e) if in_cell_xfs => {
            let id = xml::attr(e, "numFmtId").unwrap_or_default();
            let date = match custom.iter().find(|(c, _)| *c == id) {
                Some((_, date)) => *date,
                None => id.parse().is_ok_and(is_builtin_date),
            };
            styles.push(date);
        }
        _ => {}
    })?;
    Ok(styles)
}

/// Los formatos integrados de fecha y hora (ECMA-376, 18.8.30).
fn is_builtin_date(id: u32) -> bool {
    matches!(id, 14..=22 | 45..=47)
}

/// Un código de formato propio es de fecha u hora si usa `d`, `m`, `y`, `h` o `s` fuera de
/// los textos literales: comillas, corchetes (colores, condiciones, `[h]`), escapes con `\` y
/// el carácter que sigue a `_` o `*` (relleno).
fn is_date_code(code: &str) -> bool {
    let mut chars = code.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => while chars.next().is_some_and(|c| c != '"') {},
            '[' => while chars.next().is_some_and(|c| c != ']') {},
            '\\' | '_' | '*' => {
                chars.next();
            }
            c if "dmyhsDMYHS".contains(c) => return true,
            _ => {}
        }
    }
    false
}

/// Qué estilos son fechas y desde cuándo cuenta la serie.
struct Dates {
    styles: Vec<bool>,
    epoch_1904: bool,
}

impl Dates {
    fn of_style(&self, style: Option<usize>) -> bool {
        style.is_some_and(|s| self.styles.get(s).copied().unwrap_or(false))
    }

    /// `2026-12-06`, `2026-12-06 14:30` o `14:30` (los segundos, solo si los hay).
    fn format(&self, serial: f64) -> Option<String> {
        if !serial.is_finite() || serial < 0.0 || serial > 2_958_466.0 {
            return None;
        }
        let mut days = serial.trunc() as i64;
        let mut seconds = ((serial - serial.trunc()) * 86_400.0).round() as i64;
        if seconds == 86_400 {
            days += 1;
            seconds = 0;
        }
        let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
        let time = if s > 0 {
            format!("{h:02}:{m:02}:{s:02}")
        } else {
            format!("{h:02}:{m:02}")
        };
        // el día 0 de 1900 no es una fecha: es una hora sola
        if days == 0 && !self.epoch_1904 {
            return Some(time);
        }
        // la serie de 1900 toma 1900 como bisiesto (como Lotus 1-2-3): desde el 1 de marzo de
        // 1900 la cuenta desde el 30 de diciembre de 1899 es exacta; antes, corre un día
        let unix_days = days - if self.epoch_1904 { 24_107 } else { 25_569 };
        let (y, mo, d) = civil_from_days(unix_days);
        let date = format!("{y:04}-{mo:02}-{d:02}");
        Some(if seconds == 0 {
            date
        } else {
            format!("{date} {time}")
        })
    }
}

/// Año, mes y día de un número de días desde 1970-01-01 (algoritmo civil de Howard Hinnant).
pub(crate) fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// Textos compartidos; la guía fonética (`rPh`, japonés) no es parte del valor.
fn shared_strings(xml: &str) -> Result<Vec<String>> {
    let mut all = vec![];
    let mut text = String::new();
    let (mut in_t, mut in_phonetic) = (false, false);
    xml::walk(xml, |ev| match ev {
        Ev::Open("si", _) => text.clear(),
        Ev::Close("si") => all.push(text.clone()),
        Ev::Open("rPh", _) => in_phonetic = true,
        Ev::Close("rPh") => in_phonetic = false,
        Ev::Open("t", _) => in_t = true,
        Ev::Close("t") => in_t = false,
        Ev::Text(t) if in_t && !in_phonetic => text.push_str(t),
        _ => {}
    })?;
    Ok(all)
}

/// Filas de una hoja con su número real y cada celda en su columna (`B7` va en la segunda).
fn rows(xml: &str, shared: &[String], dates: &Dates) -> Result<Vec<(u32, Vec<String>)>> {
    let mut rows = vec![];
    let mut cells: Vec<String> = vec![];
    let mut row = 0u32;
    let (mut col, mut next_col) = (0usize, 0usize);
    let mut kind = String::new();
    let mut date = false;
    let mut value = String::new();
    let (mut in_value, mut in_phonetic) = (false, false);
    xml::walk(xml, |ev| match ev {
        Ev::Open("row", e) => {
            row = xml::attr(e, "r")
                .and_then(|r| r.parse().ok())
                .unwrap_or(row + 1);
            cells.clear();
            next_col = 0;
        }
        Ev::Open("c", e) => {
            col = xml::attr(e, "r")
                .and_then(|r| column(&r))
                .unwrap_or(next_col);
            kind = xml::attr(e, "t").unwrap_or_default();
            date = dates.of_style(xml::attr(e, "s").and_then(|s| s.parse().ok()));
            value.clear();
        }
        Ev::Open("v" | "t", _) => in_value = true,
        Ev::Close("v" | "t") => in_value = false,
        Ev::Open("rPh", _) => in_phonetic = true,
        Ev::Close("rPh") => in_phonetic = false,
        Ev::Text(t) if in_value && !in_phonetic => value.push_str(t),
        Ev::Close("c") => {
            next_col = col + 1;
            if col < MAX_COLS {
                if cells.len() <= col {
                    cells.resize(col + 1, String::new());
                }
                cells[col] = cell_value(&kind, &value, shared, date.then_some(dates));
            }
        }
        Ev::Close("row") => rows.push((row, std::mem::take(&mut cells))),
        _ => {}
    })?;
    Ok(rows)
}

/// El valor de una celda; `dates` solo si su estilo es de fecha. Las `t="d"` ya vienen en ISO.
fn cell_value(kind: &str, raw: &str, shared: &[String], dates: Option<&Dates>) -> String {
    let text = match kind {
        "s" => raw
            .trim()
            .parse::<usize>()
            .ok()
            .and_then(|i| shared.get(i).cloned())
            .unwrap_or_default(),
        "b" if raw.trim() == "1" => "TRUE".into(),
        "b" => "FALSE".into(),
        "" | "n" => dates
            .and_then(|d| d.format(raw.trim().parse().ok()?))
            .unwrap_or_else(|| raw.to_owned()),
        _ => raw.to_owned(),
    };
    super::clean(&text)
}

/// Columna (0-based) de una referencia `AB12`.
fn column(reference: &str) -> Option<usize> {
    let letters: Vec<u8> = reference
        .bytes()
        .take_while(u8::is_ascii_alphabetic)
        .collect();
    if letters.is_empty() {
        return None;
    }
    let n = letters.iter().fold(0usize, |n, b| {
        n * 26 + usize::from(b.to_ascii_uppercase() - b'A') + 1
    });
    Some(n - 1)
}

#[cfg(test)]
mod tests {
    use super::{Dates, column, date_styles, is_date_code};

    #[test]
    fn column_letters() {
        assert_eq!(column("A1"), Some(0));
        assert_eq!(column("B7"), Some(1));
        assert_eq!(column("AA3"), Some(26));
        assert_eq!(column("7"), None);
    }

    #[test]
    fn date_serials_become_dates() {
        let d1900 = Dates {
            styles: vec![],
            epoch_1904: false,
        };
        assert_eq!(d1900.format(46362.0).as_deref(), Some("2026-12-06"));
        assert_eq!(
            d1900.format(46362.0 + 14.5 / 24.0).as_deref(),
            Some("2026-12-06 14:30")
        );
        assert_eq!(d1900.format(0.75).as_deref(), Some("18:00"));
        assert_eq!(d1900.format(61.0).as_deref(), Some("1900-03-01"));
        assert_eq!(d1900.format(-1.0), None);
        let d1904 = Dates {
            styles: vec![],
            epoch_1904: true,
        };
        assert_eq!(d1904.format(0.0).as_deref(), Some("1904-01-01"));
        assert_eq!(d1904.format(44900.0).as_deref(), Some("2026-12-06"));
    }

    #[test]
    fn date_formats_from_the_styles() {
        assert!(is_date_code("dd/mm/yyyy"));
        assert!(is_date_code("[$-409]h:mm AM/PM"));
        assert!(!is_date_code("0.00"));
        assert!(!is_date_code("General"));
        assert!(!is_date_code(r#"#,##0 "days""#));
        assert!(!is_date_code("[Red]0.0"));
        let styles = r#"<styleSheet>
            <numFmts><numFmt numFmtId="164" formatCode="d mmm yy"/><numFmt numFmtId="165" formatCode="0.0%"/></numFmts>
            <cellStyleXfs><xf numFmtId="14"/></cellStyleXfs>
            <cellXfs><xf numFmtId="0"/><xf numFmtId="14"/><xf numFmtId="164"/><xf numFmtId="165"/><xf numFmtId="4"/></cellXfs>
            </styleSheet>"#;
        assert_eq!(
            date_styles(styles).unwrap(),
            [false, true, true, false, false]
        );
    }
}
