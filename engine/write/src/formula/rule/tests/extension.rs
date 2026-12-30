//! The formulas that name a sheet: the sheet names added to them, and the
//! forms refused only in them.

use super::{EVERY_USE, FormulaError, RuleFormulaError, RuleUse, extension, plain, prepare_rule};

/// The answer for `formula` of a rule of the sheet `Orders`.
fn ask(formula: &str, used: RuleUse) -> Result<super::RuleFormula, RuleFormulaError> {
    prepare_rule(formula, "Orders", used)
}

/// The uses that write a formula that names a sheet.
const EXTENDED: [RuleUse; 3] = [
    RuleUse::ListSource,
    RuleUse::ValidationFormula,
    RuleUse::FormatFormula,
];

#[test]
fn the_rule_sheet_is_added_to_each_reference_with_no_sheet() {
    for (formula, written) in [
        (
            "COUNTIF(Lists!$A:$A,$H2)>0",
            "COUNTIF(Lists!$A:$A,Orders!$H2)>0",
        ),
        ("Lists!A1+$A1:$B2", "Lists!A1+Orders!$A1:$B2"),
        (
            "SUM(Lists!A1,A:A,1:3)",
            "SUM(Lists!A1,Orders!A:A,Orders!1:3)",
        ),
        ("SUM(Lists!A1:B2,C3)", "SUM(Lists!A1:B2,Orders!C3)"),
        ("Lists!A1+ListItems+B1", "Lists!A1+ListItems+Orders!B1"),
        (
            "XLOOKUP(B1,Lists!A:A,Lists!B:B)",
            "_xlfn.XLOOKUP(Orders!B1,Lists!A:A,Lists!B:B)",
        ),
        ("Lists!A1&\"_x0041_ B1\"", "Lists!A1&\"_x0041_ B1\""),
        ("Lists!A1+#REF!", "Lists!A1+#REF!"),
    ] {
        assert_eq!(
            ask(formula, RuleUse::FormatFormula),
            extension(written),
            "{formula}"
        );
    }
}

#[test]
fn the_rule_sheet_is_quoted_as_a_formula_needs() {
    for (sheet, written) in [
        ("Orders", "Lists!A1+Orders!$H2"),
        ("S 1", "Lists!A1+'S 1'!$H2"),
        ("O'Neil 1", "Lists!A1+'O''Neil 1'!$H2"),
        ("A1", "Lists!A1+'A1'!$H2"),
    ] {
        assert_eq!(
            prepare_rule("Lists!A1+$H2", sheet, RuleUse::ValidationFormula),
            extension(written),
            "{sheet}"
        );
    }
}

#[test]
fn a_threshold_that_names_a_sheet_is_refused() {
    for formula in ["Lists!$A$1", "Lists!Items", "Orders!$A$1"] {
        assert_eq!(
            ask(formula, RuleUse::FormatThreshold),
            Err(RuleFormulaError::ThresholdOtherSheet),
            "{formula}"
        );
    }
    assert_eq!(ask("$A$1", RuleUse::FormatThreshold), plain("$A$1"));
}

#[test]
fn a_data_validation_that_names_a_sheet_takes_no_lambda_parameter() {
    let formula = "LET(x,Lists!A1,x)";
    for used in [RuleUse::ListSource, RuleUse::ValidationFormula] {
        assert_eq!(
            ask(formula, used),
            Err(RuleFormulaError::LambdaParameter),
            "{used:?}"
        );
    }
    assert_eq!(
        ask(formula, RuleUse::FormatFormula),
        extension("_xlfn.LET(_xlpm.x,Lists!A1,_xlpm.x)")
    );
}

#[test]
fn a_colon_outside_a_function_is_inside_one_reference_and_spaced_columns_or_rows_are_refused() {
    for formula in [
        "Lists!A1:Lists!B2",
        "(Lists!A1:Lists!B2)",
        "Lists!A1:INDEX(Lists!A:A,3)",
        "INDEX(Lists!A:A,3):B2",
        "Lists!A1+(B1):B2",
        "Lists!A1 :B2",
        "Lists!A1: B2",
        "Lists!A1+Items:B2",
        "Lists!A1+B2:Items",
        "SUM(1)+Lists!A1:Lists!B2",
        "SUM((Lists!A1:Lists!B2))",
        "SUM(Lists!1 : 3)",
        "SUM(Lists!X1,A :C)",
        "Lists!A1+A :C",
        "Lists!A :C",
    ] {
        for used in EXTENDED {
            assert_eq!(
                ask(formula, used),
                Err(RuleFormulaError::RangeOperator),
                "{formula} {used:?}"
            );
        }
    }
    for (formula, written) in [
        (
            "SUM(Lists!A1:INDEX(Lists!A:A,3))>0",
            "SUM(Lists!A1:INDEX(Lists!A:A,3))>0",
        ),
        ("SUM(Lists!A1:Lists!B2)", "SUM(Lists!A1:Lists!B2)"),
        ("SUM((1),Lists!A1:Lists!B2)", "SUM((1),Lists!A1:Lists!B2)"),
        ("SUM(Lists!A1:B2)", "SUM(Lists!A1:B2)"),
        ("SUM(Lists!A:B)", "SUM(Lists!A:B)"),
        ("SUM((1),Lists!1:3)", "SUM((1),Lists!1:3)"),
    ] {
        assert_eq!(
            ask(formula, RuleUse::ValidationFormula),
            extension(written),
            "{formula}"
        );
    }
}

#[test]
fn a_list_that_uses_cells_of_a_named_sheet_is_that_reference_alone() {
    for formula in [
        "Lists!$A$1:$A$20",
        "Lists!A1",
        "Lists!A:A",
        "Lists!1:3",
        "Lists!Items",
        "INDEX(Lists!Items,1)",
        "Lists!MyFn(1)",
        "Lists!#REF!",
    ] {
        assert_eq!(
            ask(formula, RuleUse::ListSource),
            extension(formula),
            "{formula}"
        );
    }
    for formula in [
        "(Lists!A1:A5)",
        "(Lists!A1)",
        "INDEX(Lists!A1:A5,1)",
        "Lists!A1+1",
        "+Lists!A1",
        "Lists!A1+Lists!B1",
        "Lists!Items+Lists!A1",
        "SUM(Lists!A1:Lists!B2)",
    ] {
        assert_eq!(
            ask(formula, RuleUse::ListSource),
            Err(RuleFormulaError::ListNotReference),
            "{formula}"
        );
    }
}

#[test]
fn a_formula_that_is_a_range_of_a_named_sheet_alone_is_refused() {
    for formula in [
        "Lists!A1:A5",
        "Lists!A1:A1",
        "Lists!A:A",
        "Lists!1:3",
        "(Lists!A1:A5)",
        " ( (Lists!A1:A5) ) ",
    ] {
        for used in [RuleUse::ValidationFormula, RuleUse::FormatFormula] {
            assert_eq!(
                ask(formula, used),
                Err(RuleFormulaError::OtherSheetRange),
                "{formula} {used:?}"
            );
        }
    }
    for formula in [
        "Settings!$B$1",
        "(Settings!$B$1)",
        "SUM(Lists!A1:A5)",
        "(SUM(Lists!A1:A5))",
        "Lists!A1:A5+1",
        "1+Lists!A1:A5",
        "(Lists!A1:A5)+(1)",
        "Lists!Items",
        "Lists!MyFn(1)",
    ] {
        for used in [RuleUse::ValidationFormula, RuleUse::FormatFormula] {
            assert_eq!(ask(formula, used), extension(formula), "{formula} {used:?}");
        }
    }
}

#[test]
fn the_length_is_counted_after_the_sheet_names_are_added() {
    // `Lists!A1&B1&"…"` is 14 units and the string; `Orders!` adds 7.
    let fits = format!("Lists!A1&B1&\"{}\"", "a".repeat(8_171));
    let written = format!("Lists!A1&Orders!B1&\"{}\"", "a".repeat(8_171));
    let over = format!("Lists!A1&B1&\"{}\"", "a".repeat(8_172));
    for used in [RuleUse::ValidationFormula, RuleUse::FormatFormula] {
        assert_eq!(ask(&fits, used), extension(&written), "{used:?}");
        assert_eq!(
            ask(&over, used),
            Err(RuleFormulaError::Formula(FormulaError::TooLong {
                units: 8_193
            })),
            "{used:?}"
        );
    }
    for used in EVERY_USE {
        let long = "a".repeat(8_193);
        assert_eq!(
            ask(&long, used),
            Err(RuleFormulaError::Formula(FormulaError::TooLong {
                units: 8_193
            })),
            "{used:?}"
        );
    }
}

#[test]
fn the_checks_of_a_formula_that_names_a_sheet_run_in_order() {
    for (formula, used, error) in [
        (
            "LET(x,Lists!A1,x):B2",
            RuleUse::FormatThreshold,
            RuleFormulaError::ThresholdOtherSheet,
        ),
        (
            "LET(x,Lists!A1,x):B2",
            RuleUse::ValidationFormula,
            RuleFormulaError::LambdaParameter,
        ),
        (
            "Lists!A1:Lists!B2",
            RuleUse::ListSource,
            RuleFormulaError::RangeOperator,
        ),
    ] {
        assert_eq!(ask(formula, used), Err(error), "{formula} {used:?}");
    }
}

#[test]
fn only_the_second_cell_of_a_range_of_two_cells_takes_no_sheet_name() {
    for (formula, written) in [
        (
            "SUM(Lists!X1,INDEX(A:A,1):B2)",
            "SUM(Lists!X1,INDEX(Orders!A:A,1):Orders!B2)",
        ),
        (
            "SUM(Lists!X1,(A1):B2)",
            "SUM(Lists!X1,(Orders!A1):Orders!B2)",
        ),
        (
            "SUM(Lists!X1,A1 : B2)",
            "SUM(Lists!X1,Orders!A1 : Orders!B2)",
        ),
        ("SUM(Lists!A1 : B2)", "SUM(Lists!A1 : Orders!B2)"),
        ("SUM(Lists!A1 :B2)", "SUM(Lists!A1 :Orders!B2)"),
        ("SUM(Lists!A1:Lists!B2:C3)", "SUM(Lists!A1:Lists!B2:C3)"),
    ] {
        for used in [RuleUse::ValidationFormula, RuleUse::FormatFormula] {
            assert_eq!(ask(formula, used), extension(written), "{formula} {used:?}");
        }
    }
}

// With the rule's sheet added, the engine itself reads each of these as
// holding a range of sheets (`Items:Orders`, `B2:Orders`), or the formula as
// written already holds one once a sheet name is written without quotes.
#[test]
fn a_colon_before_a_sheet_name_that_reads_as_a_range_of_sheets_is_refused() {
    for formula in [
        "SUM(Items:'Beta'!A1)",
        "SUM(Items:A1)+Beta!A1",
        "SUM(A1:B2:C3)+Beta!A1",
        "SUM(Lists!X1,Items:B2)",
        "SUM(Lists!X1,A1:B2:C3)",
        "SUM(Lists!X1,A1:B2:C3:D4)",
        "SUM(Lists!A1:B2:C3)",
    ] {
        for used in [RuleUse::ValidationFormula, RuleUse::FormatFormula] {
            assert_eq!(
                ask(formula, used),
                Err(RuleFormulaError::RangeOperator),
                "{formula} {used:?}"
            );
        }
    }
}

#[test]
fn a_sheet_name_directly_after_a_name_or_a_number_is_refused() {
    for formula in ["X'Beta'!A1", "1'Beta'!A1"] {
        for used in [RuleUse::ValidationFormula, RuleUse::FormatFormula] {
            assert_eq!(
                ask(formula, used),
                Err(RuleFormulaError::StrayBang),
                "{formula} {used:?}"
            );
        }
    }
}

#[test]
fn a_range_of_two_cells_followed_by_another_colon_is_refused_outside_a_function() {
    for formula in ["Lists!A1:B2:C3", "(Lists!A1:B2:C3)", "Lists!X1+A1:B2:C3"] {
        for used in EXTENDED {
            assert_eq!(
                ask(formula, used),
                Err(RuleFormulaError::RangeOperator),
                "{formula} {used:?}"
            );
        }
    }
}

#[test]
fn a_list_is_judged_with_the_sheet_names_added() {
    // `Orders` is the sheet of the rule: a formula that names it is refused
    // as a formula that names a sheet.
    for formula in [
        "Lists!Items+A1",
        "Orders!Items+A1",
        "OFFSET(A1,0,0,COUNTA(Lists!Items))",
    ] {
        assert_eq!(
            ask(formula, RuleUse::ListSource),
            Err(RuleFormulaError::ListNotReference),
            "{formula}"
        );
    }
    assert_eq!(
        ask("OFFSET(Lists!Items,1,0)", RuleUse::ListSource),
        extension("OFFSET(Lists!Items,1,0)")
    );
    assert_eq!(
        ask("Lists!Items+A1", RuleUse::ValidationFormula),
        extension("Lists!Items+Orders!A1")
    );
}

#[test]
fn a_list_is_written_without_the_whitespace_around_it() {
    for (formula, written) in [
        (" Lists!A1:B2 ", "Lists!A1:B2"),
        ("\r\n\tLists!$A$1:$A$20\n", "Lists!$A$1:$A$20"),
        ("  Lists!Items ", "Lists!Items"),
        (" OFFSET(Lists!Items, 1, 0) ", "OFFSET(Lists!Items, 1, 0)"),
    ] {
        assert_eq!(
            ask(formula, RuleUse::ListSource),
            extension(written),
            "{formula}"
        );
    }
    for used in [RuleUse::ValidationFormula, RuleUse::FormatFormula] {
        assert_eq!(ask(" Lists!A1 ", used), extension(" Lists!A1 "), "{used:?}");
    }
    assert_eq!(ask(" A1 ", RuleUse::ListSource), plain(" A1 "));
}

#[test]
fn a_list_that_is_not_one_reference_is_refused_before_its_length() {
    // With `Orders!` in front of `B1` this formula is 8,193 units, past the
    // most a formula holds.
    let over = format!("Lists!A1&B1&\"{}\"", "a".repeat(8_172));
    assert_eq!(
        ask(&over, RuleUse::ListSource),
        Err(RuleFormulaError::ListNotReference)
    );
}
