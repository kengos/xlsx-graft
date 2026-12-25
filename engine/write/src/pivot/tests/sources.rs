//! Which pivot cache definitions `PivotRefresh::apply` marks: a cache is
//! marked when the sheet, table or defined name its `worksheetSource` names
//! is on one of the sheet parts given, and for no other source.

use super::{
    ALPHA, CACHE1, CACHE2, DATA, NS, Spec, cache, defined, marked, marked_in, refresh, zip,
};

/// The `worksheetSource` element with `attributes`.
fn source(attributes: &str) -> String {
    format!("<worksheetSource {attributes}/>")
}

#[test]
fn a_source_by_sheet_is_marked_when_that_sheet_is_given_letter_case_aside() {
    let cases = [
        (r#"ref="A1:C5" sheet="Data""#, DATA, true),
        (r#"sheet="DATA""#, DATA, true),
        (r#"sheet="data""#, DATA, true),
        (r#"sheet="Data""#, ALPHA, false),
        (r#"sheet="Alpha""#, DATA, false),
        (r#"sheet="Alpha""#, ALPHA, true),
        (r#"sheet="Missing""#, DATA, false),
        (r#"ref="A1:C5""#, DATA, false),
        ("", DATA, false),
    ];
    for (attributes, given, expected) in cases {
        let found = marked(&source(attributes), &[given]);
        assert_eq!(found == [CACHE1], expected, "{attributes} given {given}");
    }
}

#[test]
fn a_sheet_name_with_an_escape_is_read_as_the_name_the_workbook_gives_the_sheet() {
    let caches = [cache(&source(r#"sheet="data_x0020_SHEET""#))];
    let spec = Spec {
        sheets: &["Alpha", "Data Sheet"],
        caches: &caches,
        ..Spec::default()
    };
    assert_eq!(marked_in(&spec, &[DATA]), [CACHE1]);
    assert_eq!(marked_in(&spec, &[ALPHA]), Vec::<String>::new());
}

#[test]
fn a_source_in_another_workbook_is_not_marked() {
    for attributes in [
        r#"r:id="rId1" sheet="Data""#,
        r#"r:id="rId1" name="Src""#,
        r#"r:id="rId1""#,
    ] {
        assert_eq!(
            marked(&source(attributes), &[DATA, ALPHA]),
            Vec::<String>::new()
        );
    }
}

#[test]
fn a_source_with_no_worksheet_source_is_not_marked() {
    let consolidation = format!(
        r#"<pivotCacheDefinition xmlns="{NS}"><cacheSource type="consolidation"><consolidation/></cacheSource></pivotCacheDefinition>"#
    );
    let spec = Spec::two(std::slice::from_ref(&consolidation));
    assert_eq!(marked_in(&spec, &[DATA, ALPHA]), Vec::<String>::new());
}

#[test]
fn a_source_by_table_name_or_display_name_is_marked_for_the_sheet_that_has_the_table() {
    let table = format!(r#"<table xmlns="{NS}" name="Tbl" displayName="TblShown" ref="A1:C5"/>"#);
    let tables = [(2, table)];
    let cases = [
        (r#"name="Tbl""#, DATA, true),
        (r#"name="tbl""#, DATA, true),
        (r#"name="TBLSHOWN""#, DATA, true),
        (r#"name="Tbl" sheet="Alpha""#, DATA, true),
        (r#"name="Tbl""#, ALPHA, false),
        (r#"name="Other""#, DATA, false),
    ];
    for (attributes, given, expected) in cases {
        let caches = [cache(&source(attributes))];
        let spec = Spec {
            tables: &tables,
            ..Spec::two(&caches)
        };
        assert_eq!(
            marked_in(&spec, &[given]) == [CACHE1],
            expected,
            "{attributes} {given}"
        );
    }
}

#[test]
fn a_source_by_defined_name_is_marked_for_the_sheets_its_formula_names() {
    let names = defined(&[
        ("Src", "", "Data!$A$1:$C$5"),
        ("Lower", "", "data!$A$1"),
        ("Both", "", "Data!A1+Alpha!A1"),
        ("Moving", "", "OFFSET(Data!$A$1,0,0,COUNTA(Data!$A:$A),3)"),
    ]);
    let cases = [
        (r#"name="Src""#, DATA, true),
        (r#"name="src""#, DATA, true),
        (r#"name="Src""#, ALPHA, false),
        (r#"name="Src" sheet="Alpha""#, DATA, true),
        (r#"name="Lower""#, DATA, true),
        (r#"name="Both""#, DATA, true),
        (r#"name="Both""#, ALPHA, true),
        (r#"name="Moving""#, DATA, true),
        (r#"name="Moving""#, ALPHA, false),
    ];
    for (attributes, given, expected) in cases {
        let caches = [cache(&source(attributes))];
        let spec = Spec {
            defined: names.clone(),
            ..Spec::two(&caches)
        };
        assert_eq!(
            marked_in(&spec, &[given]) == [CACHE1],
            expected,
            "{attributes} {given}"
        );
    }
}

#[test]
fn a_defined_name_scoped_to_the_sheet_of_the_source_is_read_before_the_workbooks() {
    let names = defined(&[("Src", "0", "Alpha!$A$1"), ("Src", "", "Data!$A$1")]);
    let cases = [
        (r#"name="Src" sheet="Alpha""#, ALPHA, true),
        (r#"name="Src" sheet="Alpha""#, DATA, false),
        (r#"name="Src" sheet="Data""#, DATA, true),
        (r#"name="Src" sheet="Data""#, ALPHA, false),
        (r#"name="Src""#, DATA, true),
        (r#"name="Src""#, ALPHA, false),
        (r#"name="Src" sheet="Missing""#, DATA, true),
    ];
    for (attributes, given, expected) in cases {
        let caches = [cache(&source(attributes))];
        let spec = Spec {
            defined: names.clone(),
            ..Spec::two(&caches)
        };
        assert_eq!(
            marked_in(&spec, &[given]) == [CACHE1],
            expected,
            "{attributes} {given}"
        );
    }
}

#[test]
fn a_3d_defined_name_marks_the_cache_for_each_sheet_from_its_first_to_its_last() {
    let names = defined(&[
        ("Span", "", "Beta:Gamma!$A$1"),
        ("Back", "", "Gamma:Beta!$A$1"),
        ("Lost", "", "Beta:Nowhere!$A$1"),
    ]);
    let sheets = ["Alpha", "Beta", "Gamma", "Delta"];
    let parts = [
        "/xl/worksheets/sheet1.xml",
        "/xl/worksheets/sheet2.xml",
        "/xl/worksheets/sheet3.xml",
        "/xl/worksheets/sheet4.xml",
    ];
    for (name, expected) in [
        ("Span", [false, true, true, false]),
        ("Back", [false, true, true, false]),
        ("Lost", [false, false, false, false]),
    ] {
        let caches = [cache(&source(&format!(r#"name="{name}""#)))];
        let spec = Spec {
            sheets: &sheets,
            defined: names.clone(),
            caches: &caches,
            ..Spec::default()
        };
        for (part, expected) in parts.iter().zip(expected) {
            assert_eq!(
                marked_in(&spec, &[part]) == [CACHE1],
                expected,
                "{name} {part}"
            );
        }
    }
}

#[test]
fn a_defined_name_that_does_not_name_a_sheet_of_this_workbook_is_not_marked() {
    let names = defined(&[
        ("Outer", "", "Inner"),
        ("Inner", "", "Data!$A$1"),
        ("Bad", "", "Data!$A$1+_xD800_"),
        ("External", "", "[1]Data!$A$1"),
        ("Gone", "", "Nowhere!$A$1"),
        ("Const", "", "1+2"),
    ]);
    let cases = [
        ("Outer", false),
        ("Inner", true),
        ("Bad", false),
        ("External", false),
        ("Gone", false),
        ("Const", false),
        ("Unknown", false),
    ];
    for (name, expected) in cases {
        let caches = [cache(&source(&format!(r#"name="{name}""#)))];
        let spec = Spec {
            defined: names.clone(),
            ..Spec::two(&caches)
        };
        assert_eq!(
            marked_in(&spec, &[DATA, ALPHA]) == [CACHE1],
            expected,
            "{name}"
        );
    }
}

#[test]
fn parts_that_are_not_sheets_of_the_workbook_given_mark_nothing() {
    let caches = [cache(&source(r#"sheet="Data""#))];
    let given = ["/xl/workbook.xml", "/xl/nothing.xml", CACHE1];
    assert_eq!(marked_in(&Spec::two(&caches), &given), Vec::<String>::new());
}

#[test]
fn only_the_caches_whose_source_is_given_are_marked_in_the_order_of_the_parts() {
    let caches = [
        cache(&source(r#"sheet="Data""#)),
        cache(&source(r#"sheet="Alpha""#)),
    ];
    let spec = Spec::two(&caches);
    assert_eq!(marked_in(&spec, &[DATA]), [CACHE1]);
    assert_eq!(marked_in(&spec, &[ALPHA]), [CACHE2]);
    assert_eq!(marked_in(&spec, &[ALPHA, DATA]), [CACHE1, CACHE2]);
    let run = refresh(zip(&spec), &[ALPHA]);
    assert!(run.holds(&caches[0]));
}

#[test]
fn a_defined_name_with_no_sheet_hides_a_table_of_the_same_name() {
    let names = defined(&[("X", "", "Data!$A$1+_xD800_")]);
    let table = format!(r#"<table xmlns="{NS}" name="X" displayName="X" ref="A1:C5"/>"#);
    let tables = [(2, table)];
    let caches = [cache(&source(r#"name="X""#))];
    let spec = Spec {
        defined: names,
        tables: &tables,
        ..Spec::two(&caches)
    };
    assert_eq!(marked_in(&spec, &[DATA]), Vec::<String>::new());
}

#[test]
fn a_scope_counts_the_chartsheets_before_a_worksheet() {
    // `localSheetId` 1 is the second sheet, `Data`, with a chartsheet first.
    let names = defined(&[("Src", "1", "Data!$A$1"), ("Src", "0", "Alpha!$A$1")]);
    let caches = [cache(&source(r#"name="Src" sheet="Data""#))];
    let spec = Spec {
        sheets: &["Alpha", "Data"],
        defined: names,
        caches: &caches,
        chart_first: true,
        ..Spec::default()
    };
    assert_eq!(marked_in(&spec, &[DATA]), [CACHE1]);
    // Sheet 1 is a chartsheet, so no worksheet part is given for it.
    assert_eq!(marked_in(&spec, &[ALPHA]), Vec::<String>::new());
}

#[test]
fn only_the_first_worksheet_source_of_the_cache_source_is_read() {
    let two = r#"<worksheetSource sheet="Alpha"/><worksheetSource sheet="Data"/>"#;
    assert_eq!(marked(two, &[ALPHA]), [CACHE1]);
    assert_eq!(marked(two, &[DATA]), Vec::<String>::new());
}

#[test]
fn a_worksheet_source_after_other_elements_of_the_cache_source_is_read() {
    let after = r#"<x></x><y><z/></y><worksheetSource sheet="Data"/>"#;
    assert_eq!(marked(after, &[DATA]), [CACHE1]);
}

#[test]
fn a_worksheet_source_outside_the_cache_source_is_not_read() {
    let outside = format!(
        r#"<pivotCacheDefinition xmlns="{NS}"><cacheSource><consolidation/></cacheSource><cacheFields><worksheetSource sheet="Data"/></cacheFields></pivotCacheDefinition>"#
    );
    let nested = format!(
        r#"<pivotCacheDefinition xmlns="{NS}"><cacheSource><a><worksheetSource sheet="Data"/></a></cacheSource></pivotCacheDefinition>"#
    );
    for text in [outside, nested] {
        let spec = Spec::two(std::slice::from_ref(&text));
        assert_eq!(marked_in(&spec, &[DATA]), Vec::<String>::new(), "{text}");
    }
}

#[test]
fn an_id_outside_the_relationships_namespace_and_another_attribute_in_it_are_not_an_r_id() {
    for attributes in [r#"id="1" sheet="Data""#, r#"r:x="2" sheet="Data""#] {
        assert_eq!(
            marked(&source(attributes), &[DATA]),
            [CACHE1],
            "{attributes}"
        );
    }
}

#[test]
fn a_3d_defined_name_marks_the_cache_for_each_sheet_from_its_first_to_its_last_and_for_no_sheet_outside()
 {
    let names: Vec<String> = (1..=30).map(|n| format!("S{n}")).collect();
    let sheets: Vec<&str> = names.iter().map(String::as_str).collect();
    let defined = defined(&[("Span", "", "S3:S27!$A$1")]);
    let caches = [cache(&source(r#"name="Span""#))];
    let spec = Spec {
        sheets: &sheets,
        defined,
        caches: &caches,
        ..Spec::default()
    };
    for (n, expected) in [(2, false), (3, true), (15, true), (27, true), (28, false)] {
        let part = format!("/xl/worksheets/sheet{n}.xml");
        assert_eq!(
            marked_in(&spec, &[&part]) == [CACHE1],
            expected,
            "sheet {n}"
        );
    }
}

#[test]
fn no_sheet_given_marks_nothing() {
    assert_eq!(marked(r#"sheet="Data""#, &[]), Vec::<String>::new());
}

#[test]
fn the_ranges_of_a_defined_name_are_sorted_and_merged_and_mark_the_cache_for_the_sheets_they_name()
{
    use super::super::sources::{Sources, merged};
    use crate::structure::model::Workbook;
    use xlsx_graft_diagnostics::Diagnostics;

    let names: Vec<String> = (1..=8).map(|n| format!("S{n}")).collect();
    let sheets: Vec<&str> = names.iter().map(String::as_str).collect();
    let formula = "S1:S3!A1+S2:S5!A1+S7!A1+S7!A2+S1!A1";
    let defined = defined(&[("Many", "", formula)]);
    let caches = [cache(&source(r#"name="Many""#))];
    let spec = Spec {
        sheets: &sheets,
        defined,
        caches: &caches,
        ..Spec::default()
    };
    let mut package = super::open(zip(&spec));
    let workbook = Workbook::read(&mut package, &Default::default(), &mut Diagnostics::new());
    let sources = Sources::new(&package, &workbook.unwrap().unwrap());
    assert_eq!(sources.sheets_of(formula), [0..=4, 6..=6]);
    for n in 1..=8 {
        let part = format!("/xl/worksheets/sheet{n}.xml");
        let expected = n != 6 && n != 8;
        assert_eq!(marked_in(&spec, &[&part]) == [CACHE1], expected, "S{n}");
    }
    // Ranges that touch are joined, and a range inside another is joined into it.
    assert_eq!(
        merged(vec![5..=6, 0..=1, 2..=3, 1..=1, 8..=8]),
        [0..=3, 5..=6, 8..=8]
    );
    let absorbed = merged(vec![0..=9, 2..=3]);
    assert_eq!(absorbed.len(), 1);
    assert_eq!((absorbed[0].start(), absorbed[0].end()), (&0, &9));
}

/// Whether the cache of `worksheetSource` `attributes` is marked for the
/// sheet part `given`, in the workbook of `Alpha` and `Data` whose defined
/// names are `names` (name, `localSheetId` and formula) and where `Data` has
/// the table of `table`, the attributes that name it.
fn marked_with(
    names: &[(&str, &str, &str)],
    table: Option<&str>,
    attributes: &str,
    given: &str,
) -> bool {
    let tables: Vec<(usize, String)> = (table.into_iter())
        .map(|table| {
            let xml = format!(r#"<table xmlns="{NS}" {table} ref="A1:C5"/>"#);
            (2, xml)
        })
        .collect();
    let caches = [cache(&source(attributes))];
    let spec = Spec {
        defined: defined(names),
        tables: &tables,
        ..Spec::two(&caches)
    };
    marked_in(&spec, &[given]) == [CACHE1]
}

#[test]
fn a_defined_name_and_the_name_of_a_source_are_compared_with_their_escapes_undone() {
    for (name, named) in [
        ("R_x0061_te", "Rate"),
        ("Rate", "R_x0061_te"),
        ("R_x0041_TE", "rate"),
        ("Rate", "R_x0041_TE"),
    ] {
        let names = [(name, "", "Data!$A$1")];
        let attributes = format!(r#"name="{named}""#);
        assert!(
            marked_with(&names, None, &attributes, DATA),
            "{name} {named}"
        );
    }
}

#[test]
fn a_table_name_and_the_name_of_a_source_are_compared_with_their_escapes_undone() {
    let cases = [
        (r#"name="S_x0061_les""#, "Sales"),
        (r#"name="Sales""#, "S_x0061_les"),
        (r#"displayName="S_x0061_les""#, "Sales"),
        (r#"displayName="Sales""#, "S_x0061_les"),
        (r#"displayName="S_x0041_LES""#, "sales"),
    ];
    for (table, named) in cases {
        let attributes = format!(r#"name="{named}""#);
        assert!(
            marked_with(&[], Some(table), &attributes, DATA),
            "{table} {named}"
        );
    }
}

#[test]
fn a_sheet_scoped_defined_name_whose_name_has_an_escape_is_read_before_the_workbooks() {
    let names = [("S_x0072_c", "0", "Alpha!$A$1"), ("Src", "", "Data!$A$1")];
    let attributes = r#"name="Src" sheet="Alpha""#;
    assert!(marked_with(&names, None, attributes, ALPHA));
    assert!(!marked_with(&names, None, attributes, DATA));
}

#[test]
fn the_last_of_several_definitions_of_a_name_in_a_scope_is_used() {
    for names in [
        [("Src", "", "Alpha!$A$1"), ("SRC", "", "Data!$A$1")],
        [("Src", "", "Alpha!$A$1"), ("S_x0072_c", "", "Data!$A$1")],
    ] {
        assert!(
            marked_with(&names, None, r#"name="Src""#, DATA),
            "{names:?}"
        );
        assert!(
            !marked_with(&names, None, r#"name="Src""#, ALPHA),
            "{names:?}"
        );
    }
}

#[test]
fn a_last_definition_that_names_no_sheet_leaves_the_cache_unmarked() {
    let names = [("Src", "", "Data!$A$1"), ("Src", "", "1+2")];
    for given in [DATA, ALPHA] {
        assert!(
            !marked_with(&names, None, r#"name="Src""#, given),
            "{given}"
        );
    }
}
