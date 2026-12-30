//! The workbook the tests of `sheets` and `defined_names` build: a zip of
//! stored entries holding worksheets of given names.

/// A workbook of one worksheet for each of `names`, each as the XML of the
/// `name` attribute writes it, with `after_sheets` following `sheets` in the
/// workbook part, at the returned path in a directory that is removed when the
/// returned handle drops.
pub(super) fn workbook(names: &[&str], after_sheets: &str) -> (tempfile::TempDir, String) {
    const TYPES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let rels = |body: &str| {
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>"#
        )
    };
    let rel = |n: usize, kind: &str, target: &str| {
        format!(r#"<Relationship Id="rId{n}" Type="{TYPES}/{kind}" Target="{target}"/>"#)
    };
    let (mut tags, mut related) = (String::new(), String::new());
    let mut entries = Vec::new();
    for (name, n) in names.iter().zip(1..) {
        tags.push_str(&format!(
            r#"<sheet name="{name}" sheetId="{n}" r:id="rId{n}"/>"#
        ));
        related.push_str(&rel(n, "worksheet", &format!("s{n}.xml")));
        entries.push((format!("xl/s{n}.xml"), "<x/>".to_owned()));
    }
    let content_types = concat!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
        r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
        r#"<Default Extension="xml" ContentType="application/xml"/></Types>"#,
    );
    let workbook = format!(
        r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="{TYPES}"><sheets>{tags}</sheets>{after_sheets}</workbook>"#
    );
    entries.extend([
        ("[Content_Types].xml".to_owned(), content_types.to_owned()),
        (
            "_rels/.rels".to_owned(),
            rels(&rel(1, "officeDocument", "xl/workbook.xml")),
        ),
        ("xl/workbook.xml".to_owned(), workbook),
        ("xl/_rels/workbook.xml.rels".to_owned(), rels(&related)),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.xlsx");
    std::fs::write(&path, zip(&entries)).unwrap();
    let path = path.to_str().unwrap().to_owned();
    (dir, path)
}

/// A zip of the entries `(name, data)`, each stored.
fn zip(entries: &[(String, String)]) -> Vec<u8> {
    let (mut out, mut directory) = (Vec::new(), Vec::new());
    for (name, data) in entries {
        let offset = u32::try_from(out.len()).unwrap();
        let size = u32::try_from(data.len()).unwrap();
        // The fields both headers share, from the flags to the name's length.
        let mut shared = vec![0; 8];
        shared.extend(crc32(data.as_bytes()).to_le_bytes());
        shared.extend(size.to_le_bytes());
        shared.extend(size.to_le_bytes());
        shared.extend(u16::try_from(name.len()).unwrap().to_le_bytes());
        shared.extend([0; 2]);
        out.extend(b"PK\x03\x04\x14\0");
        out.extend(&shared);
        out.extend(name.as_bytes());
        out.extend(data.as_bytes());
        directory.extend(b"PK\x01\x02\x14\0\x14\0");
        directory.extend(&shared);
        directory.extend([0; 10]);
        directory.extend(offset.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let count = u16::try_from(entries.len()).unwrap();
    let start = u32::try_from(out.len()).unwrap();
    out.extend(&directory);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(u32::try_from(directory.len()).unwrap().to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0; 2]);
    out
}

/// The CRC-32 of `bytes`, as the zip format has it.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 * (crc & 1));
        }
    }
    !crc
}
