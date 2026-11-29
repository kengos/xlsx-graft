//! Tests for `PivotRefresh`, on workbooks built in memory: `sources` covers
//! which pivot cache definitions `apply` marks (by the sheet, table or defined
//! name a `worksheetSource` names, against the sheet parts given), `refresh`
//! what is written (the root's `refreshOnLoad` and nothing else) and the
//! parts that cannot be read, `retag` the rewriter on its own, and `chain` the
//! use with `StructureEdit`.

mod chain;
mod refresh;
mod retag;
mod sources;

use super::PivotRefresh;
use crate::tests::stored;
use crate::{PackageEdit, WriteLimits};
use std::io::Cursor;
use xlsx_graft_diagnostics::{Diagnostics, Limit};
use xlsx_graft_package::{Limits, Package, PartName};
use xlsx_graft_spool::MemorySpools;

pub(super) const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
pub(super) const STRICT_NS: &str = "http://purl.oclc.org/ooxml/spreadsheetml/main";
pub(super) const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const WORKBOOK: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";
const WORKSHEET: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";
const CHARTSHEET: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.chartsheet+xml";
const TABLE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml";
const CACHE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheDefinition+xml";

/// The sheet parts of the workbook `Spec::two` builds, and its first cache.
pub(super) const ALPHA: &str = "/xl/worksheets/sheet1.xml";
pub(super) const DATA: &str = "/xl/worksheets/sheet2.xml";
pub(super) const CACHE1: &str = "/xl/pivotCache/pivotCacheDefinition1.xml";
pub(super) const CACHE2: &str = "/xl/pivotCache/pivotCacheDefinition2.xml";

/// A workbook to build: `sheets` (sheet `n` is `xl/worksheets/sheet<n>.xml`),
/// the `definedNames` element, the tables (the sheet number that owns each,
/// and the table part's text), and the pivot cache definitions' texts.
#[derive(Default)]
pub(super) struct Spec<'a> {
    pub(super) sheets: &'a [&'a str],
    pub(super) defined: String,
    pub(super) tables: &'a [(usize, String)],
    pub(super) caches: &'a [String],
    /// The number of the sheet whose Relationships part targets the caches;
    /// 0 for the workbook part's.
    pub(super) cache_owner: usize,
    /// Whether sheet 1 is a chartsheet.
    pub(super) chart_first: bool,
}

impl Spec<'_> {
    /// The sheets `Alpha` and `Data`, and the caches `caches`.
    pub(super) fn two(caches: &[String]) -> Spec<'_> {
        Spec {
            sheets: &["Alpha", "Data"],
            caches,
            ..Spec::default()
        }
    }
}

/// A pivot cache definition with the root attributes `attributes` and the
/// `cacheSource` content `source`.
pub(super) fn cache_with(attributes: &str, source: &str) -> String {
    format!(
        r#"<pivotCacheDefinition xmlns="{NS}" xmlns:r="{R}" {attributes}><cacheSource type="worksheet">{source}</cacheSource><cacheFields count="0"/></pivotCacheDefinition>"#
    )
}

/// A pivot cache definition that has not been marked.
pub(super) fn cache(source: &str) -> String {
    cache_with(r#"invalid="1""#, source)
}

/// The cache `cache(source)` after it is marked.
pub(super) fn marked_cache(source: &str) -> String {
    cache_with(r#"invalid="1" refreshOnLoad="1""#, source)
}

/// The `definedNames` element of `names` (name, `localSheetId` or `""`,
/// formula).
pub(super) fn defined(names: &[(&str, &str, &str)]) -> String {
    let body: String = (names.iter())
        .map(|(name, scope, formula)| {
            let scope = if scope.is_empty() {
                String::new()
            } else {
                format!(r#" localSheetId="{scope}""#)
            };
            format!(r#"<definedName name="{name}"{scope}>{formula}</definedName>"#)
        })
        .collect();
    format!("<definedNames>{body}</definedNames>")
}

/// A Relationship element.
fn relationship(id: &str, kind: &str, target: &str) -> String {
    format!(r#"<Relationship Id="{id}" Type="{R}/{kind}" Target="{target}"/>"#)
}

/// The zip of the workbook `spec` describes, every entry stored.
pub(super) fn zip(spec: &Spec<'_>) -> Vec<u8> {
    let count = spec.sheets.len();
    let list: String = (spec.sheets.iter().zip(1..))
        .map(|(name, n)| format!(r#"<sheet name="{name}" sheetId="{n}" r:id="rId{n}"/>"#))
        .collect();
    let workbook = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{R}"><sheets>{list}</sheets>{}</workbook>"#,
        spec.defined
    );
    let mut entries: Vec<(String, &str, String)> =
        vec![("xl/workbook.xml".into(), WORKBOOK, workbook)];
    let mut book_rels: String = (1..=count)
        .map(|n| {
            let kind = if spec.chart_first && n == 1 {
                "chartsheet"
            } else {
                "worksheet"
            };
            relationship(
                &format!("rId{n}"),
                kind,
                &format!("worksheets/sheet{n}.xml"),
            )
        })
        .collect();
    for n in 1..=count {
        // Each sheet has a hyperlink to a place outside the package.
        let mut rels = format!(
            r#"<Relationship Id="rIdx" Type="{R}/hyperlink" Target="https://example.com/" TargetMode="External"/>"#
        );
        for (_, k) in (spec.tables.iter().zip(1..)).filter(|((owner, _), _)| *owner == n) {
            let target = format!("../tables/table{k}.xml");
            rels.push_str(&relationship(&format!("rIdt{k}"), "table", &target));
        }
        for k in (1..=spec.caches.len()).filter(|_| spec.cache_owner == n) {
            let target = format!("../pivotCache/pivotCacheDefinition{k}.xml");
            rels.push_str(&relationship(
                &format!("rIdc{k}"),
                "pivotCacheDefinition",
                &target,
            ));
        }
        entries.push((
            format!("xl/worksheets/sheet{n}.xml"),
            if spec.chart_first && n == 1 {
                CHARTSHEET
            } else {
                WORKSHEET
            },
            format!(r#"<worksheet xmlns="{NS}"/>"#),
        ));
        let body = format!(r#"<Relationships xmlns="{REL}">{rels}</Relationships>"#);
        entries.push((format!("xl/worksheets/_rels/sheet{n}.xml.rels"), "", body));
    }
    for (k, (_, table)) in spec.tables.iter().enumerate() {
        entries.push((
            format!("xl/tables/table{}.xml", k + 1),
            TABLE,
            table.clone(),
        ));
    }
    for (k, text) in spec.caches.iter().enumerate() {
        let k = k + 1;
        if spec.cache_owner == 0 {
            let target = format!("pivotCache/pivotCacheDefinition{k}.xml");
            book_rels.push_str(&relationship(
                &format!("rIdc{k}"),
                "pivotCacheDefinition",
                &target,
            ));
        }
        entries.push((
            format!("xl/pivotCache/pivotCacheDefinition{k}.xml"),
            CACHE,
            text.clone(),
        ));
    }
    entries.push((
        "xl/_rels/workbook.xml.rels".into(),
        "",
        format!(r#"<Relationships xmlns="{REL}">{book_rels}</Relationships>"#),
    ));
    let overrides: String = (entries.iter())
        .filter(|(_, kind, _)| !kind.is_empty())
        .map(|(name, kind, _)| format!(r#"<Override PartName="/{name}" ContentType="{kind}"/>"#))
        .collect();
    let types = format!(
        r#"<Types xmlns="{TYPES}"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{overrides}</Types>"#
    );
    let root = format!(
        r#"<Relationships xmlns="{REL}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
    );
    let mut all = vec![
        ("[Content_Types].xml".to_owned(), types),
        ("_rels/.rels".to_owned(), root),
    ];
    all.extend(entries.into_iter().map(|(name, _, text)| (name, text)));
    let pairs: Vec<(&[u8], &[u8])> = all
        .iter()
        .map(|(name, text)| (name.as_bytes(), text.as_bytes()))
        .collect();
    stored(&pairs)
}

/// The package of the zip `bytes`.
pub(super) fn open(bytes: Vec<u8>) -> Package<Cursor<Vec<u8>>> {
    let mut diagnostics = Diagnostics::new();
    let package = Package::open(Cursor::new(bytes), &Limits::default(), &mut diagnostics);
    package.unwrap().unwrap()
}

/// The part named `name`.
pub(super) fn part(name: &str) -> PartName {
    PartName::parse(name).unwrap()
}

/// A package written by an edit, and the parts `apply` marked.
pub(super) struct Run {
    /// The names of the parts `PivotRefresh::apply` returned.
    pub(super) marked: Vec<String>,
    bytes: Vec<u8>,
}

impl Run {
    /// The text of the part `name`, `None` when the package written has none.
    pub(super) fn part(&self, name: &str) -> Option<String> {
        let mut diagnostics = Diagnostics::new();
        let mut package = open(self.bytes.clone());
        let index = (package.parts().iter()).position(|part| part.name().as_str() == name)?;
        let bytes =
            (package.read_xml_part(index, Limit::default_of(1 << 24), &mut diagnostics)).unwrap();
        Some(String::from_utf8(bytes.unwrap()).unwrap())
    }

    /// Whether the written zip holds `text` as it is: a part copied from a
    /// package whose entries are stored is, a part written again is deflated.
    pub(super) fn holds(&self, text: &str) -> bool {
        let needle = text.as_bytes();
        self.bytes
            .windows(needle.len())
            .any(|window| window == needle)
    }
}

/// Writes `edit` and gives the package with the parts `marked`.
pub(super) fn finish(edit: PackageEdit<'_, Cursor<Vec<u8>>>, marked: Vec<PartName>) -> Run {
    let mut diagnostics = Diagnostics::new();
    let bytes = edit
        .finish(
            Vec::new(),
            &mut MemorySpools,
            &WriteLimits::default(),
            &mut diagnostics,
        )
        .unwrap()
        .unwrap();
    assert!(diagnostics.records().is_empty());
    let marked = marked.iter().map(ToString::to_string).collect();
    Run { marked, bytes }
}

/// Opens the package of `bytes`, marks the caches whose source is on the
/// sheet parts `given` and writes the package.
pub(super) fn refresh(bytes: Vec<u8>, given: &[&str]) -> Run {
    let mut package = open(bytes);
    let mut diagnostics = Diagnostics::new();
    let limits = WriteLimits::default();
    let pivot = PivotRefresh::open(&mut package, &limits, &mut diagnostics);
    assert!(diagnostics.records().is_empty());
    let mut edit = PackageEdit::new(package);
    let given: Vec<PartName> = given.iter().map(|name| part(name)).collect();
    let marked = pivot.unwrap().unwrap().apply(&mut edit, &given).unwrap();
    finish(edit, marked)
}

/// The names of the parts marked in the workbook `spec` describes, for the
/// sheet parts `given`.
pub(super) fn marked_in(spec: &Spec<'_>, given: &[&str]) -> Vec<String> {
    refresh(zip(spec), given).marked
}

/// The names of the parts marked in a workbook of `Alpha` and `Data` with one
/// cache whose `cacheSource` holds `source`, for the sheet parts `given`.
pub(super) fn marked(source: &str, given: &[&str]) -> Vec<String> {
    marked_in(&Spec::two(&[cache(source)]), given)
}
