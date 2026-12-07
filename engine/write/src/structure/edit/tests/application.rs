//! What `set_application` writes: the `Application` of the app part
//! (`docProps/app.xml`) replaced by `xlsx-graft`, or added when the part has
//! none, and the parts it leaves as they are.

use super::{NS, R, applied, package_raw};

const EXTENDED: &str = "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties";
const STRICT_EXTENDED: &str = "http://purl.oclc.org/ooxml/officeDocument/extendedProperties";
const APP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties";
const APP_MEDIA: &str = "application/vnd.openxmlformats-officedocument.extended-properties+xml";
const PATH: &str = "/docProps/app.xml";

/// A workbook part of the sheets `Alpha` and `Beta`.
fn workbook() -> String {
    format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{R}"><sheets><sheet name="Alpha" sheetId="1" r:id="rId1"/><sheet name="Beta" sheetId="2" r:id="rId2"/></sheets></workbook>"#
    )
}

/// The package of the workbook and the app part `app`, `None` for no app
/// part.
fn package(app: Option<&str>) -> xlsx_graft_package::Package<std::io::Cursor<Vec<u8>>> {
    let rels: String = (1..=2)
        .map(|n| {
            format!(
                r#"<Relationship Id="rId{n}" Type="{R}/worksheet" Target="worksheets/sheet{n}.xml"/>"#
            )
        })
        .collect();
    let link = format!(r#"<Relationship Id="rId2" Type="{APP_TYPE}" Target="docProps/app.xml"/>"#);
    match app {
        Some(app) => package_raw(
            &workbook(),
            &rels,
            2,
            &[("docProps/app.xml", APP_MEDIA, app)],
            &link,
        ),
        None => package_raw(&workbook(), &rels, 2, &[], ""),
    }
}

/// The text of the app part after `set_application` on a package of `app`.
fn set(app: &str) -> String {
    let output = applied(package(Some(app)), |edit| edit.set_application());
    output.part(PATH).unwrap()
}

#[test]
fn the_text_of_application_is_replaced() {
    let app = format!(
        r#"<Properties xmlns="{EXTENDED}"><Application>Microsoft Excel</Application><AppVersion>16.0300</AppVersion></Properties>"#
    );
    assert_eq!(
        set(&app),
        format!(
            r#"<Properties xmlns="{EXTENDED}"><Application>xlsx-graft</Application><AppVersion>16.0300</AppVersion></Properties>"#
        )
    );
}

#[test]
fn everything_inside_application_is_replaced_and_its_attributes_stay() {
    let app = format!(
        r#"<Properties xmlns="{EXTENDED}"><Application a="1">A &amp; B<x><y/></x><!--c--></Application></Properties>"#
    );
    assert_eq!(
        set(&app),
        format!(
            r#"<Properties xmlns="{EXTENDED}"><Application a="1">xlsx-graft</Application></Properties>"#
        )
    );
}

#[test]
fn every_application_of_the_root_is_replaced() {
    let app = format!(
        r#"<Properties xmlns="{EXTENDED}"><Application>A</Application><Company/><Application>B</Application></Properties>"#
    );
    assert_eq!(
        set(&app),
        format!(
            r#"<Properties xmlns="{EXTENDED}"><Application>xlsx-graft</Application><Company/><Application>xlsx-graft</Application></Properties>"#
        )
    );
}

#[test]
fn an_empty_application_gets_the_text() {
    let app = format!(r#"<Properties xmlns="{EXTENDED}"><Application/><Company/></Properties>"#);
    assert_eq!(
        set(&app),
        format!(
            r#"<Properties xmlns="{EXTENDED}"><Application>xlsx-graft</Application><Company/></Properties>"#
        )
    );
}

#[test]
fn a_part_without_application_gets_one_before_the_end_of_the_root() {
    let app = format!(r#"<Properties xmlns="{EXTENDED}"><Company>C</Company></Properties>"#);
    assert_eq!(
        set(&app),
        format!(
            r#"<Properties xmlns="{EXTENDED}"><Company>C</Company><Application>xlsx-graft</Application></Properties>"#
        )
    );
}

#[test]
fn an_empty_root_gets_a_start_and_an_end() {
    let app = format!(r#"<Properties xmlns="{EXTENDED}"/>"#);
    assert_eq!(
        set(&app),
        format!(
            r#"<Properties xmlns="{EXTENDED}"><Application>xlsx-graft</Application></Properties>"#
        )
    );
}

#[test]
fn the_prefix_of_the_root_is_the_prefix_of_what_is_added() {
    let app = format!(r#"<p:Properties xmlns:p="{EXTENDED}"><p:Company/></p:Properties>"#);
    assert_eq!(
        set(&app),
        format!(
            r#"<p:Properties xmlns:p="{EXTENDED}"><p:Company/><p:Application>xlsx-graft</p:Application></p:Properties>"#
        )
    );
    let app = format!(r#"<p:Properties xmlns:p="{EXTENDED}"><p:Application/></p:Properties>"#);
    assert_eq!(
        set(&app),
        format!(
            r#"<p:Properties xmlns:p="{EXTENDED}"><p:Application>xlsx-graft</p:Application></p:Properties>"#
        )
    );
    let app = format!(r#"<p:Properties xmlns:p="{EXTENDED}"/>"#);
    assert_eq!(
        set(&app),
        format!(
            r#"<p:Properties xmlns:p="{EXTENDED}"><p:Application>xlsx-graft</p:Application></p:Properties>"#
        )
    );
}

#[test]
fn a_strict_app_part_is_written_the_same_way() {
    let app = format!(
        r#"<Properties xmlns="{STRICT_EXTENDED}"><Application>X</Application></Properties>"#
    );
    assert_eq!(
        set(&app),
        format!(
            r#"<Properties xmlns="{STRICT_EXTENDED}"><Application>xlsx-graft</Application></Properties>"#
        )
    );
}

#[test]
fn an_application_of_another_namespace_or_below_the_root_is_left_as_it_is_and_an_application_is_added_to_the_root()
 {
    let app = format!(
        r#"<Properties xmlns="{EXTENDED}"><Application xmlns="urn:other">X</Application><Manager><Application>Y</Application></Manager></Properties>"#
    );
    assert_eq!(
        set(&app),
        format!(
            r#"<Properties xmlns="{EXTENDED}"><Application xmlns="urn:other">X</Application><Manager><Application>Y</Application></Manager><Application>xlsx-graft</Application></Properties>"#
        )
    );
}

#[test]
fn the_sheet_lists_are_also_removed_when_a_sheet_is_renamed() {
    let app = format!(
        r#"<Properties xmlns="{EXTENDED}" xmlns:vt="urn:vt"><Application>X</Application><HeadingPairs><vt:vector/></HeadingPairs><TitlesOfParts><vt:vector/></TitlesOfParts></Properties>"#
    );
    let output = applied(package(Some(&app)), |edit| {
        edit.rename_sheet("Beta", "Gamma").unwrap();
        edit.set_application();
    });
    assert_eq!(
        output.part(PATH).unwrap(),
        format!(
            r#"<Properties xmlns="{EXTENDED}" xmlns:vt="urn:vt"><Application>xlsx-graft</Application></Properties>"#
        )
    );
}

#[test]
fn the_sheet_lists_stay_when_only_the_application_is_set() {
    let app = format!(
        r#"<Properties xmlns="{EXTENDED}" xmlns:vt="urn:vt"><Application>X</Application><TitlesOfParts><vt:vector/></TitlesOfParts></Properties>"#
    );
    assert_eq!(
        set(&app),
        format!(
            r#"<Properties xmlns="{EXTENDED}" xmlns:vt="urn:vt"><Application>xlsx-graft</Application><TitlesOfParts><vt:vector/></TitlesOfParts></Properties>"#
        )
    );
    let output = applied(package(Some(&app)), |edit| edit.set_application());
    assert!(output.holds(&workbook()));
}

#[test]
fn a_package_without_an_app_part_or_with_one_that_is_not_xml_is_left_as_it_is() {
    let output = applied(package(None), |edit| edit.set_application());
    assert_eq!(
        output.names(),
        [
            "/_rels/.rels",
            "/xl/workbook.xml",
            "/xl/_rels/workbook.xml.rels",
            "/xl/worksheets/sheet1.xml",
            "/xl/worksheets/sheet2.xml"
        ]
    );
    let broken = "<Properties><Application>";
    let output = applied(package(Some(broken)), |edit| edit.set_application());
    assert!(output.holds(broken));
}

#[test]
fn without_set_application_the_app_part_is_not_written() {
    let app =
        format!(r#"<Properties xmlns="{EXTENDED}"><Application>X</Application></Properties>"#);
    let output = applied(package(Some(&app)), |edit| {
        edit.move_sheet("Beta", 0).unwrap();
    });
    assert!(output.holds(&app));
}
