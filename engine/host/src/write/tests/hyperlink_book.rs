//! The workbook the tests of the `hyperlink` op open, and what they read of a
//! workbook written.

use super::auto_filter::{MAIN, R, STRICT};
use crate::support::{main_rels, rel_of, rels, zip, zip_entry, zip_names};

/// The part of the sheet `Data` and its Relationships part.
pub(super) const DATA: &str = "xl/worksheets/sheet1.xml";
pub(super) const DATA_RELS: &str = "xl/worksheets/_rels/sheet1.xml.rels";

/// The type of the relationship of a link.
pub(super) const LINK: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";

/// The start of the sheet `Data`, up to its links.
pub(super) const HEAD: &str = concat!(
    r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" "#,
    r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#,
    r#"<sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData>"#,
);

/// A relationship of a link, to `target`.
pub(super) fn link_rel(id: &str, target: &str) -> String {
    format!(r#"<Relationship Id="{id}" Type="{LINK}" Target="{target}" TargetMode="External"/>"#)
}

/// A workbook of the sheets `Data` (with `links` after its rows and the
/// relationships `related`), `My Data` and `Odd[1]` (both empty) and `Chart` (a
/// chartsheet), and the defined names `Total` of the workbook, `Own` of `Data` and
/// `Other` of `My Data`.
pub(super) fn linked(links: &str, related: &str) -> Vec<u8> {
    book(&format!("{HEAD}{links}</worksheet>"), &rels(related))
}

/// As [`linked`], with the whole parts `data` and `data_rels`.
pub(super) fn book(data: &str, data_rels: &str) -> Vec<u8> {
    book_with(data, data_rels, &[])
}

/// As [`book`], with the parts `more` after the others: each its name, its content
/// type (empty for that of its extension) and its text.
pub(super) fn book_with(data: &str, data_rels: &str, more: &[(&str, &str, &str)]) -> Vec<u8> {
    let sheets = ["Data", "My Data", "Odd[1]", "Chart"];
    let entries: String = ((1..).zip(sheets))
        .map(|(n, name)| format!(r#"<sheet name="{name}" sheetId="{n}" r:id="rId{n}"/>"#))
        .collect();
    let names = concat!(
        r#"<definedName name="Total">Data!$A$1</definedName>"#,
        r#"<definedName name="Own" localSheetId="0">Data!$A$1</definedName>"#,
        r#"<definedName name="Other" localSheetId="1">Data!$A$1</definedName>"#,
    );
    let main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let book = format!(
        r#"<workbook xmlns="{main}" xmlns:r="{R}"><sheets>{entries}</sheets><definedNames>{names}</definedNames></workbook>"#
    );
    let related = |n: u8, kind: &str| {
        let target = format!("{kind}s/sheet{n}.xml");
        rel_of(&format!("rId{n}"), &format!("{R}/{kind}"), &target)
    };
    let kinds = ["worksheet", "worksheet", "worksheet", "chartsheet"];
    let book_rels: String = ((1..).zip(kinds))
        .map(|(n, kind)| related(n, kind))
        .collect();
    let part = |name: &str, kind: &str| {
        format!(
            r#"<Override PartName="/xl/{name}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.{kind}+xml"/>"#
        )
    };
    let parts: String = ((1..).zip(kinds))
        .map(|(n, kind): (u8, _)| part(&format!("{kind}s/sheet{n}"), kind))
        .collect();
    let overrides: String = (more.iter().filter(|(_, kind, _)| !kind.is_empty()))
        .map(|(name, kind, _)| format!(r#"<Override PartName="/{name}" ContentType="{kind}"/>"#))
        .collect();
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{}{parts}{overrides}</Types>"#,
        part("workbook", "sheet.main"),
    );
    let plain = format!(r#"<worksheet xmlns="{main}"><sheetData/></worksheet>"#);
    let chart = format!(
        r#"<chartsheet xmlns="{main}"><sheetViews><sheetView workbookViewId="0"/></sheetViews></chartsheet>"#
    );
    let (main_rels, book_rels) = (main_rels(), rels(&book_rels));
    let mut parts = vec![
        ("[Content_Types].xml", types.as_str()),
        ("_rels/.rels", main_rels.as_str()),
        ("xl/workbook.xml", &book),
        ("xl/_rels/workbook.xml.rels", &book_rels),
        (DATA, data),
        (DATA_RELS, data_rels),
        ("xl/worksheets/sheet2.xml", &plain),
        ("xl/worksheets/sheet3.xml", &plain),
        ("xl/chartsheets/sheet4.xml", &chart),
    ];
    parts.extend(more.iter().map(|(name, _, text)| (*name, *text)));
    zip(&parts)
}

/// The `hyperlink` op of the sheet `Data` on `range`, with the JSON `rest`.
pub(super) fn link(range: &str, rest: &str) -> String {
    format!(r#"{{"op":"hyperlink","sheet":"Data","range":"{range}",{rest}}}"#)
}

/// The part `name` of `bytes`.
pub(super) fn part(bytes: &[u8], name: &str) -> String {
    zip_entry(bytes, name).unwrap_or_else(|| panic!("no {name}"))
}

/// What the sheet `Data` has after its rows, up to the end of its root.
pub(super) fn links_of(bytes: &[u8]) -> String {
    let sheet = part(bytes, DATA);
    let after = sheet
        .strip_prefix(HEAD)
        .unwrap_or_else(|| panic!("{sheet}"));
    after.strip_suffix("</worksheet>").unwrap().to_owned()
}

/// What the Relationships part of the sheet `Data` holds.
pub(super) fn relationships_of(bytes: &[u8]) -> String {
    let text = part(bytes, DATA_RELS);
    let start = rels("").replace("</Relationships>", "");
    let held = text
        .strip_prefix(&start)
        .unwrap_or_else(|| panic!("{text}"));
    held.strip_suffix("</Relationships>").unwrap().to_owned()
}

/// The namespace of the relationships of a Strict workbook.
pub(super) const STRICT_R: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";

/// The workbook `bytes` with the namespaces and the types of a Strict one.
pub(super) fn strict(bytes: &[u8]) -> Vec<u8> {
    let parts: Vec<(String, String)> = (zip_names(bytes).into_iter())
        .map(|name| {
            let text = part(bytes, &name);
            (name, text.replace(MAIN, STRICT).replace(R, STRICT_R))
        })
        .collect();
    let parts: Vec<(&str, &str)> = (parts.iter())
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    zip(&parts)
}
