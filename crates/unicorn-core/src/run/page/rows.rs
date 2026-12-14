//! Un bloque de líneas numeradas, y cómo se acorta cuando no entra entero.

/// Una fila de un bloque: línea, separador (`:` coincidencia, `-` contexto) y texto.
pub(super) type Row = (u32, char, String);

/// Un bloque que no entra entero: de `rows` (de mayor a menor prioridad) las que caben junto a
/// `title`, en orden de línea y con `…` en los huecos. Sin ninguna que quepa, `None`: queda la
/// ubicación para la etapa baja.
pub(super) fn abbreviated(title: &str, rows: Vec<Row>, left: usize) -> Option<(String, Vec<Row>)> {
    let mut kept: Vec<Row> = vec![];
    for row in rows {
        let at = kept.partition_point(|r| r.0 < row.0);
        kept.insert(at, row);
        if render_rows(title, &kept).chars().count() > left {
            kept.remove(at);
        }
    }
    (!kept.is_empty()).then(|| (render_rows(title, &kept), kept))
}

fn render_rows(title: &str, rows: &[Row]) -> String {
    let mut out = title.to_owned();
    let mut last = None;
    for (n, sep, text) in rows {
        if last.is_some_and(|l: u32| l + 1 < *n) {
            out.push_str("…\n");
        }
        out.push_str(&format!("{n}{sep}{text}\n"));
        last = Some(*n);
    }
    out
}
