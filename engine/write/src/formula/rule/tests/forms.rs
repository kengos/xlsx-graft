//! The forms no rule formula takes, each with a formula next to it that is
//! taken, and the order the checks run in.

use super::{EVERY_USE, FormulaError, RuleFormulaError, RuleUse, extension, plain, prepare_rule};

/// Each of `formulas` is refused with `error` wherever it is used.
fn refused(error: &RuleFormulaError, formulas: &[&str]) {
    for formula in formulas {
        for used in EVERY_USE {
            assert_eq!(
                prepare_rule(formula, "Orders", used),
                Err(error.clone()),
                "{formula} {used:?}"
            );
        }
    }
}

/// Each of `formulas` names no sheet and is written unchanged.
fn unchanged(formulas: &[&str]) {
    for formula in formulas {
        assert_eq!(
            prepare_rule(formula, "Orders", RuleUse::FormatFormula),
            plain(formula),
            "{formula}"
        );
    }
}

#[test]
fn another_workbook_and_dde_are_refused() {
    refused(
        &RuleFormulaError::OtherWorkbook,
        &[
            "[1]Sheet1!A1",
            "'C:\\d\\[b.xlsx]S'!A1",
            "[1]!x",
            "'C:\\d\\b.xlsx'!x",
            "a|b!c",
        ],
    );
    unchanged(&["\"[1]Sheet1!A1\"", "\"a|b!c\""]);
}

#[test]
fn a_range_of_sheets_is_refused() {
    refused(
        &RuleFormulaError::ThreeDReference,
        &["Sheet1:Sheet3!A1", "SUM('S 1:S 3'!A1)"],
    );
    assert_eq!(
        prepare_rule("Sheet1!A1", "Orders", RuleUse::FormatFormula),
        extension("Sheet1!A1")
    );
}

#[test]
fn a_structured_reference_is_refused() {
    refused(
        &RuleFormulaError::StructuredReference,
        &["Table1[a]", "SUM([@a])>0"],
    );
    unchanged(&["Table1", "\"Table1[a]\""]);
}

#[test]
fn an_array_constant_is_refused() {
    refused(&RuleFormulaError::ArrayConstant, &["{1,2}", "SUM({1})"]);
    unchanged(&["\"{1,2}\""]);
}

#[test]
fn a_comma_outside_the_arguments_of_a_function_is_the_union_operator() {
    refused(
        &RuleFormulaError::UnionOperator,
        &[
            "A1,B1",
            "(A1,B1)",
            "SUM((A1,B1))",
            "foo (A1,B1)",
            "SUM(A1),B1",
            "1+(A1,B1)",
        ],
    );
    unchanged(&[
        "SUM(A1,B1)",
        "SUM((A1),B1)",
        "SUM(SUM(A1),B1)",
        "OFFSET(A1,0,0)(A1,B1)",
        "A1&\",\"",
    ]);
}

#[test]
fn whitespace_between_two_values_is_the_intersection_operator() {
    refused(
        &RuleFormulaError::IntersectionOperator,
        &[
            "A1 B1",
            "A1\nB1",
            "1 2",
            "\"a\" \"b\"",
            "#N/A #REF!",
            "(A1) (B1)",
            "A1 'S 1'!B1",
            "A1:B2 $C$1",
            "foo (A1)",
            "SUM(A1 B1)",
            "A1% B1",
            "Lists!A1+A1% B1",
        ],
    );
    unchanged(&[
        "A1 = 1",
        "A1 + B1",
        "A1 &B1",
        "- A1",
        "SUM( A1 , B1 )",
        " A1 ",
        "\"A1 B1\"",
        "A1% +B1",
        "A1+ B1",
    ]);
}

#[test]
fn a_bang_is_only_that_of_a_sheet_name_and_what_it_takes() {
    refused(
        &RuleFormulaError::StrayBang,
        &[
            // The '!' ends no sheet name.
            "!A1",
            "A1+!B1",
            "Lists!A1+!B1",
            // Whitespace in the sheet prefix.
            "Lists !A1",
            "'My Sheet' !A1",
            "SUM(Lists !A1:B2)",
            // Whitespace after it.
            "Lists! A1",
            "Lists! A1+B1",
            "'S 1'!\nA1",
            "SUM(Lists! A1:B2)",
            "Lists! Items",
            // What follows it is no reference, name or #REF!.
            "Lists!(A1)",
            "Lists!#N/A",
            "Lists!1",
            "Lists!\"a\"",
            "Lists!TRUE",
            "Lists!_xlpm.x",
        ],
    );
    unchanged(&["#REF!", "A :C", "SUM(1 : 3)", "\"Lists !A1\""]);
}

#[test]
fn a_sheet_name_is_followed_by_a_reference_a_name_or_ref() {
    for formula in [
        "Lists!Items",
        "Lists!#REF!",
        "Lists!#ref!",
        "Lists!A1",
        "Lists!A:A",
        "Lists!1:3",
        "Lists!$A$1:$A$20",
        "'My Sheet'!A1",
        "INDEX(Lists!Items,1)",
        "Lists!MyFn(1)",
    ] {
        assert_eq!(
            prepare_rule(formula, "Orders", RuleUse::ListSource),
            extension(formula),
            "{formula}"
        );
    }
    assert_eq!(
        prepare_rule("Lists!A1 +B1", "Orders", RuleUse::FormatFormula),
        extension("Lists!A1 +Orders!B1")
    );
}

#[test]
fn a_sheet_name_before_an_unclosed_call_or_a_prefixed_function_name_with_no_parenthesis_is_refused()
{
    refused(
        &RuleFormulaError::StrayBang,
        &[
            "Beta!MyFn(1",
            "Beta!_xlfn.X",
            "Beta!_xlfn.X+1",
            "Beta!_xlws.X",
            "Beta!_xlfn.XLOOKUP",
            "Beta!SUM(A1",
            "1+Beta!MyFn(A1",
            "SUM(Beta!A1:Beta!MyFn(1",
            "SUM(Beta!MyFn(Gamma!A1",
        ],
    );
    // A closed call, a name, and an unclosed call with no sheet name in
    // front of it are taken.
    for (formula, written) in [
        ("Beta!SUM(A1)", "Beta!SUM(Orders!A1)"),
        ("SUM(Beta!MyFn(1)", "SUM(Beta!MyFn(1)"),
        ("SUM(Beta!A1", "SUM(Beta!A1"),
        ("Beta!MyName", "Beta!MyName"),
    ] {
        assert_eq!(
            prepare_rule(formula, "Orders", RuleUse::ValidationFormula),
            extension(written),
            "{formula}"
        );
    }
}

#[test]
fn a_formula_with_two_faults_gets_the_error_of_the_earlier_check() {
    for (formula, error) in [
        (
            "=[1]Sheet1!A1",
            RuleFormulaError::Formula(FormulaError::LeadingEquals),
        ),
        ("[1]Sheet1:Sheet3!A1", RuleFormulaError::OtherWorkbook),
        ("Sheet1:Sheet3!A1+a|b!c", RuleFormulaError::OtherWorkbook),
        ("T[a]+Sheet1:Sheet3!A1", RuleFormulaError::ThreeDReference),
        ("{1}+Table1[a]", RuleFormulaError::StructuredReference),
        ("(A1,B1)+{1}", RuleFormulaError::ArrayConstant),
        ("A1 B1+(A1,B1)", RuleFormulaError::UnionOperator),
        ("!A1+A1 B1", RuleFormulaError::IntersectionOperator),
        ("Lists!A1:Lists!B2+!A1", RuleFormulaError::StrayBang),
    ] {
        assert_eq!(
            prepare_rule(formula, "Orders", RuleUse::FormatThreshold),
            Err(error),
            "{formula}"
        );
    }
}
