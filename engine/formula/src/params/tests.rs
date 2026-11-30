//! Tests for `unprefixed_params`, driven through it: each case gives a
//! formula and the same formula with `«` and `»` around each word the
//! function reports, so a case reads as where `_xlpm.` goes (or `_xlop.`, in
//! place of the brackets of a LAMBDA's `[y]`).

use super::{required_after_optional, unprefixed_params};
use crate::{Param, Span, UnprefixedParam, analyze};

/// What `unprefixed_params` reports for `formula`, in ascending order of
/// the start of each span and none twice.
fn reported(formula: &str) -> Vec<UnprefixedParam> {
    let params = unprefixed_params(&analyze(formula));
    assert!(
        params
            .windows(2)
            .all(|pair| pair[0].span.start < pair[1].span.start),
        "spans are in ascending order and none twice: {params:?}"
    );
    params
}

/// `formula` with the span of each reported parameter between `«` and `»`.
fn marked(formula: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    for param in reported(formula) {
        let span = param.span;
        out.push_str(&formula[at..span.start]);
        out.push('«');
        out.push_str(&formula[span.start..span.end]);
        out.push('»');
        at = span.end;
    }
    out.push_str(&formula[at..]);
    out
}

/// `formula` with the span of each reported parameter replaced by its
/// prefix and the text of its name: the text a caller writes.
fn written(formula: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    for param in reported(formula) {
        out.push_str(&formula[at..param.span.start]);
        out.push_str(param.prefix);
        out.push_str(&formula[param.name.start..param.name.end]);
        at = param.span.end;
    }
    out.push_str(&formula[at..]);
    out
}

#[test]
fn a_let_name_and_the_words_after_its_value_that_name_it_are_reported() {
    assert_eq!(marked("LET(x,1,x+1)"), "LET(«x»,1,«x»+1)");
    assert_eq!(marked("LET(x,1,y,x+1,y*x)"), "LET(«x»,1,«y»,«x»+1,«y»*«x»)");
}

#[test]
fn a_let_value_that_names_the_name_it_defines_is_not_in_its_scope() {
    assert_eq!(marked("LET(x,x+1,x)"), "LET(«x»,x+1,«x»)");
}

#[test]
fn every_lambda_argument_but_the_last_is_a_parameter_and_the_last_is_its_body() {
    assert_eq!(marked("LAMBDA(x,y,x+y)"), "LAMBDA(«x»,«y»,«x»+«y»)");
    assert_eq!(marked("LAMBDA(x,y)"), "LAMBDA(«x»,y)");
    assert_eq!(marked("LAMBDA(x)"), "LAMBDA(x)");
}

#[test]
fn names_are_compared_and_the_function_is_found_without_regard_to_letter_case() {
    assert_eq!(marked("let(x,1,X+1)"), "let(«x»,1,«X»+1)");
    assert_eq!(marked("_XLFN.Lambda(x,X)"), "_XLFN.Lambda(«x»,«X»)");
}

#[test]
fn a_prefixed_let_or_lambda_is_found() {
    assert_eq!(marked("_xlfn.LET(x,1,x)"), "_xlfn.LET(«x»,1,«x»)");
    assert_eq!(
        marked("_xlfn._xlws.LET(x,1,x)"),
        "_xlfn._xlws.LET(«x»,1,«x»)"
    );
    assert_eq!(marked("_xlfn.LAMBDA(x,x)"), "_xlfn.LAMBDA(«x»,«x»)");
}

#[test]
fn a_word_outside_the_scope_is_not_reported() {
    assert_eq!(marked("LET(x,1,x)+x"), "LET(«x»,1,«x»)+x");
    assert_eq!(marked("x+LAMBDA(x,x)+x"), "x+LAMBDA(«x»,«x»)+x");
}

#[test]
fn a_redefinition_in_a_nested_call_is_reported_once_per_word() {
    assert_eq!(marked("LET(x,1,LET(x,2,x))"), "LET(«x»,1,LET(«x»,2,«x»))");
    assert_eq!(marked("LET(x,1,LAMBDA(x,x))"), "LET(«x»,1,LAMBDA(«x»,«x»))");
}

#[test]
fn a_word_that_has_the_prefix_is_not_reported_but_defines_the_name() {
    assert_eq!(
        marked("LET(_xlpm.x,1,x+_xlpm.x)"),
        "LET(_xlpm.x,1,«x»+_xlpm.x)"
    );
    assert_eq!(marked("LAMBDA(_xlpm.x,x)"), "LAMBDA(_xlpm.x,«x»)");
}

#[test]
fn a_call_of_a_bound_name_is_reported() {
    assert_eq!(
        marked("LET(f,LAMBDA(a,a+1),f(2))"),
        "LET(«f»,LAMBDA(«a»,«a»+1),«f»(2))"
    );
    assert_eq!(marked("LAMBDA(f,f (1))"), "LAMBDA(«f»,«f» (1))");
}

#[test]
fn an_argument_that_is_not_one_name_defines_nothing() {
    assert_eq!(marked("LET(a+b,1,a)"), "LET(a+b,1,a)");
    assert_eq!(marked("LET(A1,1,A1)"), "LET(A1,1,A1)");
    assert_eq!(marked("LET(1,2,3)"), "LET(1,2,3)");
    assert_eq!(marked("LET(\"x\",1,x)"), "LET(\"x\",1,x)");
    assert_eq!(marked("LET(,1,x)"), "LET(,1,x)");
}

#[test]
fn only_a_call_of_let_or_lambda_with_no_other_prefix_or_place_defines_names() {
    assert_eq!(marked("SUM(x,1,x)"), "SUM(x,1,x)");
    assert_eq!(marked("Sheet1!LET(x,1,x)"), "Sheet1!LET(x,1,x)");
    assert_eq!(marked("_xludf.LET(x,1,x)"), "_xludf.LET(x,1,x)");
    assert_eq!(marked("_xlws._xlfn.LET(x,1,x)"), "_xlws._xlfn.LET(x,1,x)");
    assert_eq!(marked("_xlfn.LET"), "_xlfn.LET");
    assert_eq!(marked("BYROW(A1,_xleta.LET)"), "BYROW(A1,_xleta.LET)");
}

#[test]
fn a_word_with_a_sheet_in_front_is_not_the_name() {
    assert_eq!(marked("LET(x,1,Sheet1!x)"), "LET(«x»,1,Sheet1!x)");
}

#[test]
fn commas_inside_brackets_braces_strings_and_calls_do_not_split_arguments() {
    assert_eq!(marked("LET(x,SUM(1,2),x)"), "LET(«x»,SUM(1,2),«x»)");
    assert_eq!(marked("LET(x,{1,2;3,4},x)"), "LET(«x»,{1,2;3,4},«x»)");
    assert_eq!(marked("LET(x,\"a,b)\",x)"), "LET(«x»,\"a,b)\",«x»)");
    assert_eq!(marked("LET(x,T[a,b],x)"), "LET(«x»,T[a,b],«x»)");
    assert_eq!(marked("LET(x,(1,2),x)"), "LET(«x»,(1,2),«x»)");
}

#[test]
fn spaces_around_an_argument_do_not_matter() {
    assert_eq!(marked("LET( x , 1 , x )"), "LET( «x» , 1 , «x» )");
}

#[test]
fn a_call_that_is_not_closed_has_its_scope_up_to_the_end() {
    assert_eq!(marked("LET(x,1,x"), "LET(«x»,1,«x»");
    assert_eq!(marked("LET(x,1,x+x"), "LET(«x»,1,«x»+«x»");
}

#[test]
fn a_closing_brace_with_no_opening_one_does_not_end_the_call() {
    assert_eq!(marked("LET(x,1}+x,x)"), "LET(«x»,1}+x,«x»)");
}

#[test]
fn a_formula_without_let_or_lambda_reports_nothing() {
    assert_eq!(marked(""), "");
    assert_eq!(marked("SUM(A1:A3)+x"), "SUM(A1:A3)+x");
}

#[test]
fn a_let_with_a_name_and_no_calculation_defines_the_name_and_nothing_else() {
    assert_eq!(marked("LET(x,1)"), "LET(«x»,1)");
}

#[test]
fn commas_inside_the_parens_and_braces_of_an_argument_do_not_split_it() {
    assert_eq!(marked("LAMBDA(x,SUM(x,1))"), "LAMBDA(«x»,SUM(«x»,1))");
    assert_eq!(marked("LET(a,{1,2},a)"), "LET(«a»,{1,2},«a»)");
    assert_eq!(marked("LET(a,{1,2},{3,4},a)"), "LET(«a»,{1,2},{3,4},«a»)");
    assert_eq!(
        marked("LET(a,(1,2),b,3,a+b)"),
        "LET(«a»,(1,2),«b»,3,«a»+«b»)"
    );
}

#[test]
fn the_closing_paren_of_a_nested_call_does_not_end_the_call() {
    assert_eq!(marked("LET(x,SUM(1),x)"), "LET(«x»,SUM(1),«x»)");
    assert_eq!(marked("LET(x,1,SUM(x))+x"), "LET(«x»,1,SUM(«x»))+x");
    assert_eq!(marked("LET(x,1,((x)))"), "LET(«x»,1,((«x»)))");
}

#[test]
fn a_closing_brace_closes_a_brace_and_a_paren_that_is_open_but_not_the_call() {
    assert_eq!(marked("LET(x,{1},x)"), "LET(«x»,{1},«x»)");
    assert_eq!(marked("LET(x,(1},x)"), "LET(«x»,(1},«x»)");
}

#[test]
fn a_call_left_open_with_a_paren_inside_it_ends_at_the_end_of_the_formula() {
    assert_eq!(marked("LET(x,(1"), "LET(«x»,(1");
    assert_eq!(marked("LET(x,1,SUM(x"), "LET(«x»,1,SUM(«x»");
    assert_eq!(marked("LET(x,1,LET(y,x"), "LET(«x»,1,LET(«y»,«x»");
}

#[test]
fn a_prefixed_name_with_no_paren_after_it_is_no_call() {
    assert_eq!(marked("_xlfn.LET+x"), "_xlfn.LET+x");
    assert_eq!(marked("_xlfn.LET,x,1,x"), "_xlfn.LET,x,1,x");
    assert_eq!(marked("(LET)(x,1,x)"), "(LET)(x,1,x)");
}

#[test]
fn a_paren_that_follows_something_else_than_the_name_of_let_or_lambda_opens_no_call() {
    assert_eq!(marked("(x,1,x)"), "(x,1,x)");
    assert_eq!(marked("SUM(LET,x,1,x)"), "SUM(LET,x,1,x)");
    assert_eq!(marked("LET {x,1,x}"), "LET {x,1,x}");
}

#[test]
fn a_word_with_a_sheet_or_a_book_in_front_is_not_prefixed_inside_a_scope() {
    assert_eq!(
        marked("LET(x,1,Sheet1!x+x+[1]Sheet1!x)"),
        "LET(«x»,1,Sheet1!x+«x»+[1]Sheet1!x)"
    );
    assert_eq!(marked("LET(x,1,Sheet1!x(1))"), "LET(«x»,1,Sheet1!x(1))");
}

#[test]
fn a_brace_or_paren_closed_with_nothing_open_changes_nothing() {
    assert_eq!(marked("}+LET(x,1,x)"), "}+LET(«x»,1,«x»)");
    assert_eq!(marked(")+LET(x,1,x)"), ")+LET(«x»,1,«x»)");
    assert_eq!(marked("LET(x,1,x)}+x"), "LET(«x»,1,«x»)}+x");
}

#[test]
fn the_scopes_of_one_name_that_overlap_or_touch_report_each_word_once() {
    assert_eq!(
        marked("LET(x,1,LET(x,2,x)+x)+LET(x,3,x)+x"),
        "LET(«x»,1,LET(«x»,2,«x»)+«x»)+LET(«x»,3,«x»)+x"
    );
    assert_eq!(marked("LET(x,1,x,2,x)"), "LET(«x»,1,«x»,2,«x»)");
}

#[test]
fn a_formula_of_many_nested_lets_is_read() {
    let depth = 2_000;
    let formula = format!("{}x{}", "LET(x,1,".repeat(depth), ")".repeat(depth));
    let read = analyze(&formula);
    assert_eq!(unprefixed_params(&read).len(), depth + 1);
}

#[test]
fn a_brace_closed_inside_an_argument_leaves_the_commas_after_it_to_split_the_arguments() {
    assert_eq!(marked("LET(a,{1},b,2,a+b)"), "LET(«a»,{1},«b»,2,«a»+«b»)");
}

#[test]
fn a_call_with_a_prefix_or_passed_is_not_a_word_of_a_parameter() {
    assert_eq!(marked("LET(x,1,_xlfn.x(1))"), "LET(«x»,1,_xlfn.x(1))");
    assert_eq!(
        marked("LET(x,1,BYROW(A1,_xleta.x))"),
        "LET(«x»,1,BYROW(A1,_xleta.x))"
    );
}

#[test]
fn a_word_between_two_scopes_of_the_same_name_is_not_reported() {
    assert_eq!(
        marked("LET(x,1,x)+x+LET(x,3,x)"),
        "LET(«x»,1,«x»)+x+LET(«x»,3,«x»)"
    );
}

#[test]
fn a_word_after_a_nested_scope_of_the_same_name_is_reported_when_the_outer_scope_holds_it() {
    assert_eq!(
        marked("LET(x,1,LET(x,2,x)+x)"),
        "LET(«x»,1,LET(«x»,2,«x»)+«x»)"
    );
}

#[test]
fn a_plain_word_is_reported_with_the_name_it_covers_and_the_parameter_prefix() {
    let params = reported("LAMBDA(x,x)");
    assert_eq!(params.len(), 2);
    for param in params {
        assert_eq!(param.span, param.name);
        assert_eq!(param.prefix, "_xlpm.");
    }
}

#[test]
fn a_bracketed_name_in_a_lambda_argument_but_the_last_is_an_optional_parameter() {
    let params = reported("LAMBDA(x,[y],y)");
    assert_eq!(params.len(), 3);
    let (span, name, prefix) = (params[1].span, params[1].name, params[1].prefix);
    assert_eq!(
        ("[y]", "y", "_xlop."),
        (
            &"LAMBDA(x,[y],y)"[span.start..span.end],
            &"LAMBDA(x,[y],y)"[name.start..name.end],
            prefix
        )
    );
    assert_eq!(params[2].prefix, "_xlpm.");
    assert_eq!(
        marked("LAMBDA(x,[y],IF(ISOMITTED(y),x,x+y))"),
        "LAMBDA(«x»,«[y]»,IF(ISOMITTED(«y»),«x»,«x»+«y»))"
    );
    assert_eq!(
        written("LAMBDA(x,[y],IF(ISOMITTED(y),x,x+y))"),
        "LAMBDA(_xlpm.x,_xlop.y,IF(ISOMITTED(_xlpm.y),_xlpm.x,_xlpm.x+_xlpm.y))"
    );
    assert_eq!(
        written("LAMBDA([x],IF(ISOMITTED(x),0,x))"),
        "LAMBDA(_xlop.x,IF(ISOMITTED(_xlpm.x),0,_xlpm.x))"
    );
    assert_eq!(
        written("LET(f,LAMBDA(x,[y],x),f(1))"),
        "LET(_xlpm.f,LAMBDA(_xlpm.x,_xlop.y,_xlpm.x),_xlpm.f(1))"
    );
    assert_eq!(
        written("LAMBDA([y],[z],y+z)"),
        "LAMBDA(_xlop.y,_xlop.z,_xlpm.y+_xlpm.z)"
    );
    assert_eq!(written("lambda([Y],y)"), "lambda(_xlop.Y,_xlpm.y)");
    // Pins the current result. Whether a name that starts with `$` or `\`
    // is refused is not decided in this PR.
    assert_eq!(written("LAMBDA([$y],$y)"), "LAMBDA(_xlop.$y,_xlpm.$y)");
    // Whitespace around the brackets does not stop `[y]` being a definition.
    assert_eq!(
        written("LAMBDA(x, [y] ,y)"),
        "LAMBDA(_xlpm.x, _xlop.y ,_xlpm.y)"
    );
}

#[test]
fn a_bracketed_name_is_no_definition_in_a_let_or_as_the_last_lambda_argument() {
    assert_eq!(marked("LET([x],1,x)"), "LET([x],1,x)");
    assert_eq!(marked("LET(a,1,[x],2,a)"), "LET(«a»,1,[x],2,«a»)");
    assert_eq!(marked("LAMBDA(a,[x])"), "LAMBDA(«a»,[x])");
    assert_eq!(marked("LAMBDA([x])"), "LAMBDA([x])");
}

#[test]
fn a_bracket_that_does_not_hold_one_plain_name_is_no_definition() {
    for formula in [
        "LAMBDA([#This Row],1)",
        "LAMBDA([A1],A1)",
        "LAMBDA([ y ],y)",
        "LAMBDA([TRUE],TRUE)",
        "LAMBDA([false],1)",
        "LAMBDA([],1)",
        "LAMBDA([a b],1)",
        "LAMBDA([_xlfn.y],1)",
        "LAMBDA([1y],1)",
        "LAMBDA([y]+1,1)",
        "LAMBDA(T[y],1)",
        "LAMBDA([y][z],1)",
        "LAMBDA([y,1)",
    ] {
        assert_eq!(marked(formula), formula, "{formula}");
    }
}

#[test]
fn an_optional_parameter_that_is_already_prefixed_is_a_definition() {
    assert_eq!(
        marked("LAMBDA(x,_xlop.y,IF(ISOMITTED(y),x,y))"),
        "LAMBDA(«x»,_xlop.y,IF(ISOMITTED(«y»),«x»,«y»))"
    );
    assert_eq!(marked("LAMBDA(_XLOP.y,y)"), "LAMBDA(_XLOP.y,«y»)");
}

#[test]
fn a_let_or_lambda_with_whitespace_before_its_paren_defines_nothing() {
    assert_eq!(marked("LAMBDA (x,x)"), "LAMBDA (x,x)");
    assert_eq!(marked("LET (x,1,x)"), "LET (x,1,x)");
    assert_eq!(marked("_xlfn.LET\t(x,1,x)"), "_xlfn.LET\t(x,1,x)");
    assert_eq!(
        marked("LAMBDA (x,x)(1)+LET(y,1,y)"),
        "LAMBDA (x,x)(1)+LET(«y»,1,«y»)"
    );
    assert_eq!(late("LAMBDA ([x],y,x)"), Vec::new());
}

#[test]
fn a_nested_lambda_that_redefines_an_optional_name_reports_each_word_once() {
    let formula = "LAMBDA([x],LAMBDA([x],x)(1))()";
    assert_eq!(marked(formula), "LAMBDA(«[x]»,LAMBDA(«[x]»,«x»)(1))()");
    assert_eq!(
        written(formula),
        "LAMBDA(_xlop.x,LAMBDA(_xlop.x,_xlpm.x)(1))()"
    );
}

/// What `required_after_optional` reports for `formula`, as `(name, text of
/// its span)` pairs.
fn late(formula: &str) -> Vec<(String, String)> {
    required_after_optional(&analyze(formula))
        .into_iter()
        .map(|param| {
            (
                param.name,
                formula[param.span.start..param.span.end].to_owned(),
            )
        })
        .collect()
}

#[test]
fn a_lambda_parameter_required_after_an_optional_one_is_reported_with_its_span() {
    let found = |name: &str, start: usize, end: usize| Param {
        name: name.to_owned(),
        span: Span { start, end },
    };
    assert_eq!(
        required_after_optional(&analyze("LAMBDA([x],y,x)")),
        vec![found("Y", 11, 12)]
    );
    assert_eq!(
        required_after_optional(&analyze("LAMBDA(_xlop.x,_xlpm.y,1)")),
        vec![found("Y", 15, 22)]
    );
    assert_eq!(
        required_after_optional(&analyze("LAMBDA([x],y,[z],w,1)")),
        vec![found("Y", 11, 12), found("W", 17, 18)]
    );
    assert_eq!(
        required_after_optional(&analyze("lambda([x],y,1)")),
        vec![found("Y", 11, 12)]
    );
    assert_eq!(
        required_after_optional(&analyze("LAMBDA(a,LAMBDA([b],c,c)(1,2))")),
        vec![found("C", 20, 21)]
    );
    assert_eq!(
        required_after_optional(&analyze("LAMBDA([a],b,LAMBDA([c],d,1))")),
        vec![found("B", 11, 12), found("D", 24, 25)]
    );
    assert_eq!(
        required_after_optional(&analyze("LAMBDA(_XLOP.x,y,1)")),
        vec![found("Y", 15, 16)]
    );
}

#[test]
fn a_lambda_with_its_optional_parameters_last_or_none_reports_nothing() {
    for formula in [
        "LAMBDA(x,[y],x)",
        "LAMBDA([x],[y],1)",
        "LAMBDA(x,y,1)",
        "LAMBDA(a,LAMBDA([b],[c],c)(1,2))",
    ] {
        assert_eq!(late(formula), Vec::new(), "{formula}");
    }
}

#[test]
fn a_bracket_in_a_let_a_number_or_the_body_after_an_optional_one_reports_nothing() {
    for formula in ["LET(a,[x],b,1)", "LAMBDA([x],y)", "LAMBDA([x],1,y)"] {
        assert_eq!(late(formula), Vec::new(), "{formula}");
    }
}
