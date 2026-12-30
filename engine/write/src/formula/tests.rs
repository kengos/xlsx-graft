//! Tests for `prepare`, driven through it, one file per kind of promise:
//! this file holds the prefixes the table gives, the refusals, the forms
//! left as they are, the length and `spills`; `properties` holds the
//! property tests.

mod properties;

use super::{FormulaError, MAX_FORMULA_UNITS, Prepared, prepare};
use xlsx_graft_formula::MalformedReason;

/// `prepare(formula)`, which the case expects to succeed.
fn ok(formula: &str) -> Prepared {
    prepare(formula).unwrap_or_else(|error| panic!("{formula:?} is refused: {error:?}"))
}

/// The text of `prepare(formula)`.
fn text(formula: &str) -> String {
    ok(formula).text
}

#[test]
fn a_function_gets_the_prefix_the_table_gives_and_keeps_its_name_as_written() {
    for (formula, written) in [
        ("xlookup(A1,B:B,C:C)", "_xlfn.xlookup(A1,B:B,C:C)"),
        ("XLOOKUP(A1,B:B,C:C)", "_xlfn.XLOOKUP(A1,B:B,C:C)"),
        ("_xlws.sort(A1:A3)", "_xlfn._xlws.sort(A1:A3)"),
        ("SORT(A1:A3)", "_xlfn._xlws.SORT(A1:A3)"),
        ("_xlfn.SORT(A1:A3)", "_xlfn._xlws.SORT(A1:A3)"),
        ("_xlfn._xlws.SORT(A1:A3)", "_xlfn._xlws.SORT(A1:A3)"),
        ("_XLFN._XLWS.sort(A1:A3)", "_xlfn._xlws.sort(A1:A3)"),
        ("_XLFN.xlookup(1,A:A,B:B)", "_xlfn.xlookup(1,A:A,B:B)"),
        ("ANCHORARRAY(A1)", "_xlfn.ANCHORARRAY(A1)"),
        ("SINGLE(A1:A3)", "_xlfn.SINGLE(A1:A3)"),
        ("_xlfn.SUM(1)", "SUM(1)"),
        ("_xlws.SUM(1)", "SUM(1)"),
        ("_xlfn._xlws.sum(1)", "sum(1)"),
        ("SUM(1)+_xlfn.IF(1,2,3)", "SUM(1)+IF(1,2,3)"),
        (
            "SUM(xlookup(1,A:A,B:B),2)",
            "SUM(_xlfn.xlookup(1,A:A,B:B),2)",
        ),
        ("foo (B1:C1)", "foo (B1:C1)"),
        ("SUM(A1 )", "SUM(A1 )"),
    ] {
        assert_eq!(text(formula), written, "{formula}");
    }
}

#[test]
fn a_function_in_a_string_or_a_sheet_name_is_not_a_call() {
    for formula in [
        "\"xlookup(1)\"&A1",
        "'xlookup(1)'!A1",
        "T[xlookup(]",
        "Sheet1!xlookup",
    ] {
        assert_eq!(text(formula), formula, "{formula}");
    }
}

#[test]
fn a_function_with_no_prefix_in_the_table_is_refused_with_its_name() {
    for (formula, name) in [
        ("ENCODEURL(\"a\")", "ENCODEURL"),
        ("encodeurl(\"a\")", "ENCODEURL"),
        ("_xlfn.ENCODEURL(\"a\")", "ENCODEURL"),
        ("1+CALL(\"a\")", "CALL"),
        ("COPILOT(\"a\")", "COPILOT"),
        ("REGISTER.ID(\"a\")", "REGISTER.ID"),
    ] {
        assert_eq!(
            prepare(formula),
            Err(FormulaError::PrefixUnknown {
                name: name.to_owned()
            }),
            "{formula}"
        );
    }
}

#[test]
fn a_name_the_table_lacks_and_a_word_with_another_prefix_are_left_as_written() {
    for formula in [
        "MYADDIN(1)",
        "myaddin(1)+_xlfn.MYADDIN(2)",
        "_xludf.MyFn(1)",
        "_xlfn._xludf.MyFn(1)",
        "_xlws._xlfn.SORT(A1)",
        "_xlfn._xlfn.SUM(1)",
        "_xleta.SUM",
        "_xlfn.SUM",
        "Sheet1!MyFn(1)",
        "Sheet1!SORT(A1)",
        "Sheet1!SUM (A1)",
        "[1]Sheet1!SORT(A1)",
        "_xlpm.f(1)",
    ] {
        assert_eq!(text(formula), formula, "{formula}");
    }
    assert_eq!(text("_xlws.SUM(1)+_xleta.SUM"), "SUM(1)+_xleta.SUM");
}

#[test]
fn a_function_passed_as_a_value_is_left_as_written() {
    assert_eq!(
        text("BYROW(A1:A3,_xleta.SUM)"),
        "_xlfn.BYROW(A1:A3,_xleta.SUM)"
    );
}

#[test]
fn let_and_lambda_names_get_the_parameter_prefix_where_they_are_in_scope() {
    for (formula, written) in [
        ("LET(x,1,x+1)", "_xlfn.LET(_xlpm.x,1,_xlpm.x+1)"),
        (
            "LAMBDA(x,y,x+y)",
            "_xlfn.LAMBDA(_xlpm.x,_xlpm.y,_xlpm.x+_xlpm.y)",
        ),
        (
            "LET(f,LAMBDA(a,a+1),f(2))",
            "_xlfn.LET(_xlpm.f,_xlfn.LAMBDA(_xlpm.a,_xlpm.a+1),_xlpm.f(2))",
        ),
        (
            "LET(x,1,LET(x,2,x))",
            "_xlfn.LET(_xlpm.x,1,_xlfn.LET(_xlpm.x,2,_xlpm.x))",
        ),
        (
            "LET(_xlpm.x,1,x+_xlpm.x)",
            "_xlfn.LET(_xlpm.x,1,_xlpm.x+_xlpm.x)",
        ),
        ("LET(x,1,x)+x", "_xlfn.LET(_xlpm.x,1,_xlpm.x)+x"),
        ("let(x,1,X)", "_xlfn.let(_xlpm.x,1,_xlpm.X)"),
        ("_xlfn.LET(x,1,x)", "_xlfn.LET(_xlpm.x,1,_xlpm.x)"),
    ] {
        assert_eq!(text(formula), written, "{formula}");
    }
}

#[test]
fn a_call_of_a_bound_name_is_not_looked_up() {
    assert_eq!(
        text("LET(sort,1,sort(2))"),
        "_xlfn.LET(_xlpm.sort,1,_xlpm.sort(2))"
    );
    assert_eq!(
        text("LAMBDA(encodeurl,encodeurl(1))"),
        "_xlfn.LAMBDA(_xlpm.encodeurl,_xlpm.encodeurl(1))"
    );
}

#[test]
fn a_function_called_in_a_let_body_gets_its_prefix_too() {
    assert_eq!(
        text("LET(x,1,xlookup(x,A:A,B:B))"),
        "_xlfn.LET(_xlpm.x,1,_xlfn.xlookup(_xlpm.x,A:A,B:B))"
    );
    assert_eq!(
        text("LET(x,1,y,LAMBDA(a,a+x),y(2))"),
        "_xlfn.LET(_xlpm.x,1,_xlpm.y,_xlfn.LAMBDA(_xlpm.a,_xlpm.a+_xlpm.x),_xlpm.y(2))"
    );
}

#[test]
fn optional_lambda_parameters_are_saved_as_excel_saves_them() {
    // A parameter that is already prefixed is kept as written.
    assert_eq!(
        text("LAMBDA(x,_xlop.y,IF(ISOMITTED(y),x,x+y))(1,2)"),
        "_xlfn.LAMBDA(_xlpm.x,_xlop.y,IF(_xlfn.ISOMITTED(_xlpm.y),_xlpm.x,_xlpm.x+_xlpm.y))(1,2)"
    );
    // Saved by Excel for Mac 16.115.2 on 2026-11-30.
    for (formula, written) in [
        (
            "LAMBDA(x,[y],IF(ISOMITTED(y),x,x+y))(1,2)",
            "_xlfn.LAMBDA(_xlpm.x,_xlop.y,IF(_xlfn.ISOMITTED(_xlpm.y),_xlpm.x,_xlpm.x+_xlpm.y))(1,2)",
        ),
        (
            "LAMBDA([x],IF(ISOMITTED(x),0,x))()",
            "_xlfn.LAMBDA(_xlop.x,IF(_xlfn.ISOMITTED(_xlpm.x),0,_xlpm.x))()",
        ),
        (
            "LET(f,LAMBDA(x,[y],x),f(1))",
            "_xlfn.LET(_xlpm.f,_xlfn.LAMBDA(_xlpm.x,_xlop.y,_xlpm.x),_xlpm.f(1))",
        ),
        ("LAMBDA([r],1)()", "_xlfn.LAMBDA(_xlop.r,1)()"),
        ("LAMBDA([x],[y],1)()", "_xlfn.LAMBDA(_xlop.x,_xlop.y,1)()"),
    ] {
        assert_eq!(text(formula), written, "{formula}");
    }
}

#[test]
fn a_bracketed_name_with_whitespace_around_it_keeps_the_whitespace() {
    // Excel drops the whitespace when it saves the formula; `prepare` keeps
    // it, so this output differs from what Excel saves.
    assert_eq!(
        text("LAMBDA(x, [y] ,y)"),
        "_xlfn.LAMBDA(_xlpm.x, _xlop.y ,_xlpm.y)"
    );
}

#[test]
fn a_known_function_with_whitespace_before_its_paren_is_refused_with_its_name() {
    for (formula, name) in [
        ("XLOOKUP (2,A1:C1,A1:C1)", "XLOOKUP"),
        ("xlookup\t(2,A1:C1,A1:C1)", "XLOOKUP"),
        ("SUM (A1:C1)", "SUM"),
        ("_xlfn.sum (A1:C1)", "SUM"),
        ("LAMBDA (x,x)(1)", "LAMBDA"),
        ("1+IF(A1,SORT (A1:A3),2)", "SORT"),
        // One call with whitespace and no known prefix is SpaceBeforeParen, not
        // PrefixUnknown. With two calls, the error of the earlier call is
        // returned (`COPILOT(1)+SUM (1)` below).
        ("CALL (1)", "CALL"),
    ] {
        assert_eq!(
            prepare(formula),
            Err(FormulaError::SpaceBeforeParen {
                name: name.to_owned()
            }),
            "{formula}"
        );
    }
    assert_eq!(
        prepare("COPILOT(1)+SUM (1)"),
        Err(FormulaError::PrefixUnknown {
            name: "COPILOT".to_owned()
        })
    );
    let said = FormulaError::SpaceBeforeParen {
        name: "SUM".to_owned(),
    }
    .to_string();
    assert!(said.contains("SUM"), "{said}");
}

#[test]
fn spills_is_true_when_lambda_is_called_anywhere_in_the_formula() {
    for formula in [
        "LAMBDA(x,x)(1)",
        "LET(f,LAMBDA(x,x),1)",
        "LAMBDA(x,x)",
        "IF(FALSE,LAMBDA(x,x)(1),1)",
        "REDUCE(0,{1,2},LAMBDA(a,b,a+b))",
        "SUM(1,LAMBDA(x,x)(1))",
        "_xlfn.lambda(x,x)",
    ] {
        assert!(ok(formula).spills, "{formula}");
    }
    for formula in [
        "LET(x,1,x)",
        "ISOMITTED(1)",
        "SUM(1,2)",
        "Sheet1!LAMBDA(x,x)",
    ] {
        assert!(!ok(formula).spills, "{formula}");
    }
}

#[test]
fn the_spill_and_the_intersection_operators_are_refused() {
    for formula in ["A1#", "SUM(A1#)", "Sheet1!A1#+1", "A1# + 1"] {
        assert_eq!(
            prepare(formula),
            Err(FormulaError::SpillOperator),
            "{formula}"
        );
    }
    for formula in ["@A1", "1+@A1:A3", "SUM(@A1)"] {
        assert_eq!(
            prepare(formula),
            Err(FormulaError::ImplicitIntersection),
            "{formula}"
        );
    }
}

#[test]
fn a_hash_or_an_at_sign_that_is_not_the_operator_is_kept() {
    for formula in [
        "T[@a]",
        "T[[#This Row],[a]]",
        "#REF!+1",
        "\"A1#\"&\"@\"",
        "T[a]",
    ] {
        assert_eq!(text(formula), formula, "{formula}");
    }
}

#[test]
fn a_leading_equals_sign_is_refused() {
    for formula in ["=A1", "=SUM(1)", " =A1", "="] {
        assert_eq!(
            prepare(formula),
            Err(FormulaError::LeadingEquals),
            "{formula}"
        );
    }
    assert_eq!(text("1=1"), "1=1");
    assert_eq!(text("A1>=1"), "A1>=1");
}

#[test]
fn a_formula_with_no_text_is_refused_as_empty() {
    // U+3000 is white space, but a character no token of a formula starts with.
    for formula in ["", " ", " \t\n", "\u{3000}"] {
        assert_eq!(prepare(formula), Err(FormulaError::Empty), "{formula:?}");
    }
    assert_eq!(text(" 1 "), " 1 ");
}

#[test]
fn a_formula_the_reader_cannot_read_is_refused_with_the_first_reason() {
    for (formula, reason) in [
        ("\"abc", MalformedReason::UnclosedString),
        ("1+'abc", MalformedReason::UnclosedSheetName),
        ("T[a", MalformedReason::UnclosedBracket),
        ("\"a\"&_X0041_", MalformedReason::UpperCaseEscape),
    ] {
        assert_eq!(
            prepare(formula),
            Err(FormulaError::Malformed { reason }),
            "{formula}"
        );
    }
}

#[test]
fn the_first_promise_broken_in_the_order_prepare_checks_is_returned() {
    let long_call = format!("CALL(\"{}\")", "a".repeat(MAX_FORMULA_UNITS));
    for (formula, error) in [
        ("=\"abc", FormulaError::LeadingEquals),
        ("=A1#", FormulaError::LeadingEquals),
        (
            "A1#+\"abc",
            FormulaError::Malformed {
                reason: MalformedReason::UnclosedString,
            },
        ),
        ("@A1+A1#", FormulaError::ImplicitIntersection),
        ("A1#+@A1", FormulaError::SpillOperator),
        ("CALL(1)+A1#", FormulaError::SpillOperator),
        (
            "CALL(1)+COPILOT(1)",
            FormulaError::PrefixUnknown {
                name: "CALL".to_owned(),
            },
        ),
        (
            long_call.as_str(),
            FormulaError::PrefixUnknown {
                name: "CALL".to_owned(),
            },
        ),
    ] {
        assert_eq!(prepare(formula), Err(error), "{formula:.40}");
    }
}

#[test]
fn a_malformed_error_message_describes_the_reason_instead_of_the_variant_name() {
    let message = |error: FormulaError| error.to_string();
    for (reason, words) in [
        (MalformedReason::UndecodableEscape, "surrogate"),
        (MalformedReason::UpperCaseEscape, "upper-case X"),
        (
            MalformedReason::UnclosedString,
            "string with no closing quote",
        ),
        (
            MalformedReason::UnclosedSheetName,
            "sheet name with no closing quote",
        ),
        (
            MalformedReason::UnclosedBracket,
            "brackets with no closing ]",
        ),
        (MalformedReason::BracketsTooDeep, "nested too deep"),
        (MalformedReason::UnknownCharacter, "no token starts with"),
        (MalformedReason::StraySheetName, "no ! or | after it"),
    ] {
        let said = message(FormulaError::Malformed { reason });
        assert!(said.contains(words), "{said}");
        assert!(!said.contains(&format!("{reason:?}")), "{said}");
    }
    assert!(message(FormulaError::LeadingEquals).ends_with("without the '='"));
    assert_eq!(
        message(FormulaError::Empty),
        "the formula is empty or only white space"
    );
    let unknown = FormulaError::PrefixUnknown {
        name: "CALL".to_owned(),
    };
    assert!(message(unknown).contains("which prefix Excel writes for CALL"));
}

#[test]
fn a_formula_with_none_of_the_tables_functions_is_returned_unchanged_byte_for_byte() {
    for formula in [
        "A1+B2*3",
        "\"a\"&\"b\"",
        "_x0041_",
        "\"_x0041_\"",
        "\"_x005F_x0041_\"",
        "A1&\"\u{1}\"",
        "日本語+é",
        "'日本 語'!A1*2",
        "MYNAME+Sheet1!A1:B2",
        "MyFn(1,2)",
        "  A1 +  B1  ",
    ] {
        let prepared = ok(formula);
        assert_eq!(prepared.text.as_bytes(), formula.as_bytes(), "{formula:?}");
        assert!(!prepared.spills, "{formula:?}");
    }
}

#[test]
fn a_formula_of_exactly_the_most_units_is_accepted_and_one_more_is_refused() {
    let of = |units: usize| format!("\"{}\"", "a".repeat(units - 2));
    assert_eq!(text(&of(MAX_FORMULA_UNITS)).len(), MAX_FORMULA_UNITS);
    assert_eq!(
        prepare(&of(MAX_FORMULA_UNITS + 1)),
        Err(FormulaError::TooLong {
            units: MAX_FORMULA_UNITS + 1
        })
    );
}

#[test]
fn the_length_is_counted_in_utf16_units() {
    // Each emoji is 2 UTF-16 units and 4 bytes.
    let of = |emoji: usize| format!("\"{}\"", "😀".repeat(emoji));
    assert_eq!(text(&of(4_095)).encode_utf16().count(), MAX_FORMULA_UNITS);
    assert_eq!(
        prepare(&of(4_096)),
        Err(FormulaError::TooLong {
            units: MAX_FORMULA_UNITS + 2
        })
    );
}

#[test]
fn the_length_is_that_of_the_formula_with_the_prefixes_added() {
    // 8,190 units written, 8,196 with `_xlfn.` in front of `xlookup`.
    let formula = format!("xlookup(\"{}\")", "a".repeat(8_190 - "xlookup(\"\")".len()));
    assert_eq!(formula.len(), 8_190);
    assert_eq!(
        prepare(&formula),
        Err(FormulaError::TooLong { units: 8_196 })
    );
    // 8,196 units written, 8,190 with `_xlfn.` taken off `SUM`.
    let formula = format!(
        "_xlfn.SUM(\"{}\")",
        "a".repeat(8_196 - "_xlfn.SUM(\"\")".len())
    );
    assert_eq!(formula.len(), 8_196);
    assert_eq!(text(&formula).len(), 8_190);
}

#[test]
fn spills_is_true_for_a_function_whose_row_requires_dynamic_arrays() {
    for formula in [
        "FILTER(A1:A3,B1:B3)",
        "SEQUENCE(3)",
        "1+_xlfn._xlws.sort(A1:A3)",
        "SUM(1)+SEQUENCE(2)",
    ] {
        assert!(ok(formula).spills, "{formula}");
    }
}

#[test]
fn spills_is_false_for_the_rest_and_for_anchorarray_alone() {
    for formula in [
        "SUM(A1)",
        "ANCHORARRAY(A1)",
        "SINGLE(A1)",
        "\"FILTER(\"&A1",
        "A1",
        "MYADDIN(1)",
        "Sheet1!FILTER(1)",
        "_xludf.FILTER(1)",
    ] {
        assert!(!ok(formula).spills, "{formula}");
    }
}

#[test]
fn a_nested_lambda_that_redefines_an_optional_name_is_prefixed_once_per_word() {
    assert_eq!(
        text("LAMBDA([x],LAMBDA([x],x)(1))()"),
        "_xlfn.LAMBDA(_xlop.x,_xlfn.LAMBDA(_xlop.x,_xlpm.x)(1))()"
    );
}

#[test]
fn a_lambda_parameter_required_after_an_optional_one_is_refused_with_its_name() {
    let refused = |name: &str| {
        Err(FormulaError::RequiredAfterOptional {
            name: name.to_owned(),
        })
    };
    assert_eq!(prepare("LAMBDA([x],y,x)(,1)"), refused("Y"));
    assert_eq!(prepare("LAMBDA([x],y,[z],w,1)"), refused("Y"));
    assert_eq!(
        prepare("LAMBDA([a],b,LAMBDA([c],d,1)(,1))(,1)"),
        refused("B")
    );
    assert_eq!(
        FormulaError::RequiredAfterOptional {
            name: "Y".to_owned()
        }
        .to_string(),
        "the LAMBDA parameter Y is required but comes after an optional one: put the optional parameters ([x]) last"
    );
    assert_eq!(
        prepare("LAMBDA(x,[y],x)(1)"),
        Ok(Prepared {
            text: "_xlfn.LAMBDA(_xlpm.x,_xlop.y,_xlpm.x)(1)".to_owned(),
            spills: true
        })
    );
}

#[test]
fn a_required_parameter_after_an_optional_one_is_checked_after_malformed_and_before_space_before_paren_and_prefix_unknown()
 {
    assert_eq!(
        prepare("SUM (1)+LAMBDA([x],y,x)(,1)"),
        Err(FormulaError::RequiredAfterOptional {
            name: "Y".to_owned()
        })
    );
    assert_eq!(
        prepare("COPILOT(1)+LAMBDA([x],y,x)(,1)"),
        Err(FormulaError::RequiredAfterOptional {
            name: "Y".to_owned()
        })
    );
    assert_eq!(
        prepare("LAMBDA([x],y,x)(,\"a)"),
        Err(FormulaError::Malformed {
            reason: MalformedReason::UnclosedString
        })
    );
}

#[test]
fn the_spill_and_at_operators_are_refused_before_a_required_parameter_after_an_optional_one() {
    assert_eq!(
        prepare("LAMBDA([x],y,A1#)"),
        Err(FormulaError::SpillOperator)
    );
    assert_eq!(
        prepare("LAMBDA([x],y,@A1)"),
        Err(FormulaError::ImplicitIntersection)
    );
}
