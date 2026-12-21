//! Documentos armados en la prueba (zip con sus partes XML mínimas): no hay binarios versionados.
use std::io::{Cursor, Write};

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::{Kind, to_markdown};

/// Un zip con estos archivos y contenidos. También lo usan las pruebas de lectura y búsqueda.
pub(crate) fn package(files: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// Un docx con estos párrafos y tablas en `w:body`.
pub(crate) fn docx(body: &str) -> Vec<u8> {
    let styles = r#"<w:styles xmlns:w="w"><w:style w:styleId="Ttulo1"><w:name w:val="heading 1"/></w:style><w:style w:styleId="Ttulo2"><w:name w:val="heading 2"/></w:style></w:styles>"#;
    package(&[
        ("word/styles.xml", styles),
        (
            "word/document.xml",
            &format!(r#"<w:document xmlns:w="w"><w:body>{body}</w:body></w:document>"#),
        ),
    ])
}

pub(crate) fn para(style: &str, text: &str) -> String {
    let style = if style.is_empty() {
        String::new()
    } else {
        format!(r#"<w:pPr><w:pStyle w:val="{style}"/></w:pPr>"#)
    };
    format!(r#"<w:p>{style}<w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#)
}

fn convert(kind: Kind, bytes: &[u8]) -> String {
    to_markdown(kind, bytes, 1 << 20).unwrap().markdown
}

#[test]
fn docx_headings_lists_tables_and_entities() {
    let item = r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/></w:numPr></w:pPr><w:r><w:t>uno</w:t></w:r></w:p>"#;
    let table = r#"<w:tbl><w:tr><w:tc><w:p><w:r><w:t>plazo</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>días</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:t>pago</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>30 | 60</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#;
    let body = [
        para("Ttulo1", "Contrato"),
        para("", "Texto con &amp; y &#233;."),
        item.to_owned(),
        item.replace("uno", "dos"),
        para("Ttulo2", "Plazos"),
        table.to_owned(),
    ]
    .concat();
    let out = to_markdown(Kind::Docx, &docx(&body), 1 << 20).unwrap();
    assert_eq!(
        out.markdown,
        "# Contrato\n\nTexto con & y é.\n\n- uno\n- dos\n\n## Plazos\n\n\
         | plazo | días |\n|---|---|\n| pago | 30 \\| 60 |\n"
    );
    assert_eq!(out.summary, "docx, 2 headings, 1 tables");
}

#[test]
fn a_long_sheet_repeats_its_header_in_every_block() {
    let shared = r#"<sst><si><t>cliente</t></si><si><t>monto</t></si></sst>"#;
    let mut rows = String::from(
        r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row>"#,
    );
    for r in 2..=45 {
        rows.push_str(&format!(
            r#"<row r="{r}"><c r="A{r}" t="inlineStr"><is><t>c{r}</t></is></c><c r="C{r}"><v>{r}</v></c></row>"#
        ));
    }
    let bytes = package(&[
        (
            "xl/workbook.xml",
            r#"<workbook xmlns:r="r"><sheets><sheet name="Ventas" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships><Relationship Id="rId1" Type="x/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
        ),
        ("xl/sharedStrings.xml", shared),
        (
            "xl/worksheets/sheet1.xml",
            &format!("<worksheet><sheetData>{rows}</sheetData></worksheet>"),
        ),
    ]);
    let out = to_markdown(Kind::Xlsx, &bytes, 1 << 20).unwrap();
    let md = out.markdown;
    assert!(md.starts_with("## Ventas\n\n| cliente | monto |  |\n|---|---|---|\n| c2 |  | 2 |\n"));
    // la columna C (sin encabezado) queda en su lugar y el bloque 2 repite el encabezado
    assert!(md.contains(
        "### Ventas · rows 42-45\n\n| cliente | monto |  |\n|---|---|---|\n| c42 |  | 42 |"
    ));
    assert_eq!(out.summary, "xlsx, 1 sheets, 45 rows");
}

#[test]
fn pptx_slides_with_title_body_and_notes() {
    let slide = r#"<p:sld xmlns:p="p" xmlns:a="a"><p:cSld><p:spTree>
        <p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Resultados</a:t></a:r></a:p></p:txBody></p:sp>
        <p:sp><p:nvSpPr><p:nvPr><p:ph idx="1"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Ventas +10%</a:t></a:r></a:p></p:txBody></p:sp>
        <p:sp><p:nvSpPr><p:nvPr><p:ph type="sldNum"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>3</a:t></a:r></a:p></p:txBody></p:sp>
        </p:spTree></p:cSld></p:sld>"#;
    let notes = r#"<p:notes xmlns:p="p" xmlns:a="a"><p:sp><p:nvSpPr><p:nvPr><p:ph type="body"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Mencionar el Q3</a:t></a:r></a:p></p:txBody></p:sp></p:notes>"#;
    let bytes = package(&[
        (
            "ppt/presentation.xml",
            r#"<p:presentation xmlns:p="p" xmlns:r="r"><p:sldIdLst><p:sldId id="256" r:id="rId2"/></p:sldIdLst></p:presentation>"#,
        ),
        (
            "ppt/_rels/presentation.xml.rels",
            r#"<Relationships><Relationship Id="rId2" Type="x/slide" Target="slides/slide1.xml"/></Relationships>"#,
        ),
        ("ppt/slides/slide1.xml", slide),
        (
            "ppt/slides/_rels/slide1.xml.rels",
            r#"<Relationships><Relationship Id="rId1" Type="http://x/notesSlide" Target="../notesSlides/notesSlide1.xml"/></Relationships>"#,
        ),
        ("ppt/notesSlides/notesSlide1.xml", notes),
    ]);
    assert_eq!(
        convert(Kind::Pptx, &bytes),
        "## Slide 1: Resultados\n\n- Ventas +10%\n\n> notes: Mencionar el Q3\n"
    );
}

#[test]
fn odt_ods_and_odp() {
    let odt = r#"<office:document-content xmlns:office="o" xmlns:text="t"><office:body><office:text>
        <text:h text:outline-level="2">Alcance</text:h>
        <text:p>Uno<text:s/>dos<office:annotation><text:p>comentario</text:p></office:annotation></text:p>
        <text:list><text:list-item><text:p>ítem</text:p></text:list-item></text:list>
        </office:text></office:body></office:document-content>"#;
    assert_eq!(
        convert(Kind::Odt, &package(&[("content.xml", odt)])),
        "## Alcance\n\nUno dos\n\n- ítem\n"
    );

    let ods = r#"<office:document-content xmlns:office="o" xmlns:table="t" xmlns:text="x"><office:body><office:spreadsheet>
        <table:table table:name="Hoja1">
        <table:table-row><table:table-cell><text:p>producto</text:p></table:table-cell><table:table-cell><text:p>precio</text:p></table:table-cell></table:table-row>
        <table:table-row table:number-rows-repeated="2"><table:table-cell office:value-type="float" office:value="3"/><table:table-cell table:number-columns-repeated="2"><text:p>x</text:p></table:table-cell></table:table-row>
        <table:table-row table:number-rows-repeated="1048570"><table:table-cell table:number-columns-repeated="16384"/></table:table-row>
        </table:table></office:spreadsheet></office:body></office:document-content>"#;
    let out = to_markdown(Kind::Ods, &package(&[("content.xml", ods)]), 1 << 20).unwrap();
    assert_eq!(
        out.markdown,
        "## Hoja1\n\n| producto | precio |  |\n|---|---|---|\n| 3 | x | x |\n| 3 | x | x |\n"
    );
    assert_eq!(out.summary, "ods, 1 sheets, 3 rows");

    let odp = r#"<office:document-content xmlns:office="o" xmlns:draw="d" xmlns:presentation="p" xmlns:text="t"><office:body><office:presentation>
        <draw:page draw:name="p1"><draw:frame presentation:class="title"><draw:text-box><text:p>Plan</text:p></draw:text-box></draw:frame>
        <draw:frame presentation:class="outline"><draw:text-box><text:list><text:list-item><text:p>Fase 1</text:p></text:list-item></text:list></draw:text-box></draw:frame>
        <presentation:notes><draw:frame presentation:class="notes"><draw:text-box><text:p>Hablar despacio</text:p></draw:text-box></draw:frame></presentation:notes></draw:page>
        </office:presentation></office:body></office:document-content>"#;
    assert_eq!(
        convert(Kind::Odp, &package(&[("content.xml", odp)])),
        "## Slide 1: Plan\n\n- Fase 1\n\n> notes: Hablar despacio\n"
    );
}

#[test]
fn output_is_capped_and_broken_files_are_errors() {
    let body: String = (0..200)
        .map(|i| para("", &format!("párrafo {i}")))
        .collect();
    let out = to_markdown(Kind::Docx, &docx(&body), 200).unwrap();
    assert!(out.markdown.len() <= 200);
    assert!(out.summary.ends_with(", truncated"));
    assert!(to_markdown(Kind::Docx, b"no es un zip", 1 << 20).is_err());
    assert!(to_markdown(Kind::Docx, &package(&[("otro.xml", "<a/>")]), 1 << 20).is_err());
}

#[test]
fn a_cell_with_a_date_format_is_a_date() {
    let bytes = package(&[
        (
            "xl/workbook.xml",
            r#"<workbook xmlns:r="r"><sheets><sheet name="Agenda" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships><Relationship Id="rId1" Type="x/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
        ),
        (
            "xl/styles.xml",
            r#"<styleSheet><cellXfs><xf numFmtId="0"/><xf numFmtId="22"/></cellXfs></styleSheet>"#,
        ),
        (
            "xl/worksheets/sheet1.xml",
            r#"<worksheet><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>cuando</t></is></c><c r="B1" t="inlineStr"><is><t>monto</t></is></c></row><row r="2"><c r="A2" s="1"><v>46362.604166666664</v></c><c r="B2" s="0"><v>46362</v></c></row></sheetData></worksheet>"#,
        ),
    ]);
    let md = to_markdown(Kind::Xlsx, &bytes, 1 << 20).unwrap().markdown;
    assert!(md.contains("| 2026-12-06 14:30 | 46362 |"), "{md}");
}
