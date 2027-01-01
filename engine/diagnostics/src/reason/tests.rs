//! Unit tests for the reason enums: each prints as it serializes.

use super::{
    DataLimit, DataReason, EncodingReason, FormulaMalformedReason, FunctionDenial, InflateReason,
    OpReason, OpRefusal, PartKind, PartNameReason, SchemaReason, SettingReason, SheetNameReason,
    TargetApp, TargetFallback, TargetList, TargetReason, ZipDirectoryReason, ZipHeaderField,
};
use serde::Serialize;
use std::fmt::Display;

/// Asserts that `reasons` serialize as `wire` and print as the same strings.
fn assert_wire<T: Serialize + Display>(reasons: &[T], wire: &str) {
    let printed: Vec<String> = reasons.iter().map(|r| format!("\"{r}\"")).collect();
    assert_eq!(format!("[{}]", printed.join(",")), wire);
    assert_eq!(serde_json::to_string(reasons).unwrap(), wire);
}

#[test]
fn every_encoding_reason_prints_as_its_wire_string() {
    assert_wire(
        &[
            EncodingReason::OtherEncoding,
            EncodingReason::DeclarationMismatch,
            EncodingReason::InvalidUtf8,
            EncodingReason::InvalidUtf16,
            EncodingReason::Utf16WithoutBom,
        ],
        r#"["other_encoding","declaration_mismatch","invalid_utf8","invalid_utf16","utf16_without_bom"]"#,
    );
}

#[test]
fn every_zip_directory_reason_prints_as_its_wire_string() {
    assert_wire(
        &[
            ZipDirectoryReason::MissingHeader,
            ZipDirectoryReason::ExtraBytes,
            ZipDirectoryReason::Zip64RecordMissing,
            ZipDirectoryReason::TrailingBytes,
            ZipDirectoryReason::EndRecordsDisagree,
            ZipDirectoryReason::Zip64FieldMissing,
        ],
        r#"["missing_header","extra_bytes","zip64_record_missing","trailing_bytes","end_records_disagree","zip64_field_missing"]"#,
    );
}

#[test]
fn every_zip_header_field_prints_as_its_wire_string() {
    assert_wire(
        &[
            ZipHeaderField::Signature,
            ZipHeaderField::Name,
            ZipHeaderField::Flags,
            ZipHeaderField::Method,
            ZipHeaderField::Crc32,
            ZipHeaderField::CompressedSize,
            ZipHeaderField::UncompressedSize,
            ZipHeaderField::Descriptor,
        ],
        r#"["signature","name","flags","method","crc32","compressed_size","uncompressed_size","descriptor"]"#,
    );
}

#[test]
fn every_inflate_reason_prints_as_its_wire_string() {
    assert_wire(
        &[
            InflateReason::CorruptData,
            InflateReason::EndedEarly,
            InflateReason::LongerThanDeclared,
        ],
        r#"["corrupt_data","ended_early","longer_than_declared"]"#,
    );
}

#[test]
fn every_part_name_reason_prints_as_its_wire_string() {
    assert_wire(
        &[
            PartNameReason::NotUtf8,
            PartNameReason::MissingLeadingSlash,
            PartNameReason::EmptySegment,
            PartNameReason::InvalidCharacter,
            PartNameReason::EncodedSlash,
            PartNameReason::EncodedUnreserved,
            PartNameReason::EndsWithDot,
            PartNameReason::HasScheme,
            PartNameReason::HasAuthority,
        ],
        r#"["not_utf8","missing_leading_slash","empty_segment","invalid_character","encoded_slash","encoded_unreserved","ends_with_dot","has_scheme","has_authority"]"#,
    );
}

#[test]
fn every_schema_reason_prints_as_its_wire_string() {
    assert_wire(
        &[
            SchemaReason::UnexpectedElement,
            SchemaReason::UnexpectedAttribute,
            SchemaReason::MissingAttribute,
            SchemaReason::MissingElement,
            SchemaReason::UnexpectedText,
            SchemaReason::InvalidValue,
        ],
        r#"["unexpected_element","unexpected_attribute","missing_attribute","missing_element","unexpected_text","invalid_value"]"#,
    );
}

#[test]
fn every_sheet_name_reason_prints_as_its_wire_string() {
    assert_wire(
        &[
            SheetNameReason::Empty,
            SheetNameReason::TooLong,
            SheetNameReason::Character,
            SheetNameReason::Apostrophe,
        ],
        r#"["empty","too_long","character","apostrophe"]"#,
    );
}

#[test]
fn every_part_kind_prints_as_its_wire_string() {
    assert_wire(
        &[
            PartKind::Macro,
            PartKind::ExternalLink,
            PartKind::Dde,
            PartKind::Ole,
            PartKind::Activex,
            PartKind::DataConnection,
            PartKind::WebPublish,
        ],
        r#"["macro","external_link","dde","ole","activex","data_connection","web_publish"]"#,
    );
}

#[test]
fn every_formula_malformed_reason_prints_as_its_wire_string() {
    assert_wire(
        &[
            FormulaMalformedReason::UndecodableEscape,
            FormulaMalformedReason::UpperCaseEscape,
            FormulaMalformedReason::UnclosedString,
            FormulaMalformedReason::UnclosedSheetName,
            FormulaMalformedReason::UnclosedBracket,
            FormulaMalformedReason::BracketsTooDeep,
            FormulaMalformedReason::UnknownCharacter,
            FormulaMalformedReason::StraySheetName,
            FormulaMalformedReason::Markup,
        ],
        r#"["undecodable_escape","upper_case_escape","unclosed_string","unclosed_sheet_name","unclosed_bracket","brackets_too_deep","unknown_character","stray_sheet_name","markup"]"#,
    );
}

#[test]
fn every_function_denial_prints_as_its_wire_string() {
    assert_wire(
        &[FunctionDenial::Unreviewed, FunctionDenial::Unknown],
        r#"["unreviewed","unknown"]"#,
    );
}

#[test]
fn every_target_list_and_reason_prints_as_its_wire_string() {
    assert_wire(
        &[TargetList::Targets, TargetList::BestEffort],
        r#"["targets","best_effort"]"#,
    );
    assert_wire(
        &[
            TargetReason::Malformed,
            TargetReason::UnknownApp,
            TargetReason::UnknownVersion,
            TargetReason::VersionRequired,
            TargetReason::VersionNotAllowed,
            TargetReason::Empty,
            TargetReason::Overlap,
        ],
        r#"["malformed","unknown_app","unknown_version","version_required","version_not_allowed","empty","overlap"]"#,
    );
}

#[test]
fn every_target_fallback_prints_as_its_wire_string() {
    assert_wire(
        &[
            TargetFallback::Unknown,
            TargetFallback::Ignored,
            TargetFallback::ValueOnly,
            TargetFallback::NameError,
            TargetFallback::ValueError,
            TargetFallback::LegacyArray,
            TargetFallback::AsNote,
            TargetFallback::PlaceholderShape,
            TargetFallback::Degraded,
            TargetFallback::RepairPrompt,
            TargetFallback::Unopenable,
        ],
        r#"["unknown","ignored","value_only","name_error","value_error","legacy_array","as_note","placeholder_shape","degraded","repair_prompt","unopenable"]"#,
    );
}

#[test]
fn every_target_app_prints_as_its_wire_string() {
    assert_wire(
        &[
            TargetApp::Excel,
            TargetApp::ExcelMac,
            TargetApp::LibreOffice,
            TargetApp::GoogleSheets,
            TargetApp::Numbers,
            TargetApp::OnlyOffice,
        ],
        r#"["excel","excel_mac","libreoffice","google_sheets","numbers","onlyoffice"]"#,
    );
}

#[test]
fn every_op_reason_prints_as_its_wire_string() {
    assert_wire(
        OpReason::ALL,
        concat!(
            r#"["too_large","values_too_many","malformed","not_object","required","unknown_key","wrong_type","#,
            r#""out_of_range","not_date","unknown_value","missing_open","open_not_first","#,
            r#""missing_save","line_after_save","input_given","input_missing","created_on_open","#,
            r#""no_sheet_added","style_name_taken","not_color","style_undeclared","tags_too_many","#,
            r#""value_text_invalid","inexact_integer","single_cell_range","not_cell_reference","#,
            r#""not_range","not_columns","not_salt","formula_leading_equals","formula_malformed","#,
            r#""formula_prefix_unknown","formula_space_before_paren","#,
            r#""formula_required_after_optional","formula_spill_operator","#,
            r#""formula_implicit_intersection","formula_too_long","array_not_at_cell","#,
            r#""column_name_taken","destinations_too_many","url_invalid"]"#
        ),
    );
}

#[test]
fn every_op_refusal_prints_as_its_wire_string() {
    assert_wire(
        OpRefusal::ALL,
        concat!(
            r#"["core_properties_external","relationships_unknown","position_from_one","#,
            r#""position_out_of_range","sheet_missing","sheet_name_invalid","sheet_name_taken","#,
            r#""last_sheet","last_visible_sheet","sheet_hidden","sheet_id_exhausted","#,
            r#""defined_name_invalid","defined_name_table","defined_name_missing","#,
            r#""defined_names_too_many","formula_leading_equals","formula_malformed","#,
            r#""formula_sheet_missing","#,
            r#""rows_on_existing_sheet","cell_behind_rows","row_out_of_order","#,
            r#""date_out_of_range","merge_overlap","merges_too_many","sheets_with_rows_too_many","#,
            r#""column_widths_too_many","clear_on_added_sheet","#,
            r#""width_reset_on_added_sheet","format_replace_on_added_sheet","styles_missing_strict","#,
            r#""style_items_too_many","merge_table","merge_missing","not_worksheet","#,
            r#""row_heights_too_many","unmerge_on_added_sheet","row_height_on_added_sheet","#,
            r#""unprotect_on_added_sheet","metadata_unreadable","cell_in_formula","#,
            r#""rows_on_added_sheet","row_in_appended_rows","rows_replaced","rows_edited","table_header","table_array","#,
            r#""auto_filter_table","table_name_invalid","table_name_taken","table_overlap","#,
            r#""table_merge","tables_too_many","table_columns_too_many","hyperlink_overlap","hyperlink_sheet_deleted","hyperlinks_too_many","note_threaded","note_in_strict","#,
            r#""notes_unsupported","notes_too_many","held_text_too_large"]"#
        ),
    );
}

#[test]
fn every_setting_reason_prints_as_its_wire_string() {
    assert_wire(
        SettingReason::ALL,
        r#"["too_large","malformed","not_object","unknown_key","wrong_type","out_of_range","unknown_value","required","empty","duplicate","prefixed"]"#,
    );
}

#[test]
fn every_data_reason_prints_as_its_wire_string() {
    assert_wire(
        DataReason::ALL,
        r#"["not_utf8","malformed","non_finite","not_allowed","over_limit","not_object"]"#,
    );
}

#[test]
fn every_data_limit_prints_as_its_wire_string() {
    assert_wire(
        DataLimit::ALL,
        concat!(
            r#"["depth","nodes","alias_events","text_bytes","anchored_text_bytes","#,
            r#""anchored_values","schema_depth","schema_nodes","enum_values","display_formats","#,
            r#""key_path"]"#
        ),
    );
}

/// Whether `wire` is snake_case: lower-case ASCII letters and digits in
/// words joined by single underscores, with no underscore at either end.
fn is_snake_case(wire: &str) -> bool {
    !wire.is_empty()
        && wire.split('_').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// The wire strings of `all`, each paired with the enum's name.
fn spellings<T: Display>(name: &'static str, all: &[T]) -> Vec<(&'static str, String)> {
    all.iter().map(|r| (name, r.to_string())).collect()
}

#[test]
fn is_snake_case_accepts_words_with_single_underscores_and_digits() {
    assert!(is_snake_case("excel"));
    assert!(is_snake_case("crc32"));
    assert!(is_snake_case("utf16_without_bom"));
    for wire in ["", "_a", "a_", "a__b", "aB", "a-b", "a b", "Aa"] {
        assert!(!is_snake_case(wire), "{wire:?} is not snake_case");
    }
}

/// Every enum declared through `reasons!` is listed in this test. A new enum is
/// added to this list, or its wire strings are not checked. No enum is
/// exempt: a reason the engine coins is snake_case, and an enum whose values
/// would repeat the caller's own spelling does not belong in `reasons!`.
#[test]
fn every_reason_wire_string_is_snake_case() {
    let mut all = Vec::new();
    all.extend(spellings("SettingReason", SettingReason::ALL));
    all.extend(spellings("EncodingReason", EncodingReason::ALL));
    all.extend(spellings("ZipDirectoryReason", ZipDirectoryReason::ALL));
    all.extend(spellings("ZipHeaderField", ZipHeaderField::ALL));
    all.extend(spellings("InflateReason", InflateReason::ALL));
    all.extend(spellings("PartNameReason", PartNameReason::ALL));
    all.extend(spellings("SchemaReason", SchemaReason::ALL));
    all.extend(spellings("SheetNameReason", SheetNameReason::ALL));
    all.extend(spellings("PartKind", PartKind::ALL));
    all.extend(spellings(
        "FormulaMalformedReason",
        FormulaMalformedReason::ALL,
    ));
    all.extend(spellings("FunctionDenial", FunctionDenial::ALL));
    all.extend(spellings("TargetList", TargetList::ALL));
    all.extend(spellings("TargetReason", TargetReason::ALL));
    all.extend(spellings("TargetApp", TargetApp::ALL));
    all.extend(spellings("TargetFallback", TargetFallback::ALL));
    all.extend(spellings("OpReason", OpReason::ALL));
    all.extend(spellings("OpRefusal", OpRefusal::ALL));
    all.extend(spellings("DataReason", DataReason::ALL));
    all.extend(spellings("DataLimit", DataLimit::ALL));
    let not_snake: Vec<_> = all
        .iter()
        .filter(|(_, wire)| !is_snake_case(wire))
        .collect();
    assert!(not_snake.is_empty(), "not snake_case: {not_snake:?}");
}
