//! `hyperlink`: a link on a cell or a range of a sheet, read whole from its
//! JSON: the `range`, the one destination (`url`, `target` or `definedName`)
//! and the `tooltip`, checked in that order.

use super::{ContentOp, text};
use crate::write::fields::{Object, OpFault};
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_xml::is_xml_char;

/// The keys that give the destination of a link.
const DESTINATIONS: [&str; 3] = ["url", "target", "definedName"];

/// The keys a `target` takes.
pub(in crate::write) const TARGET_KEYS: &[&str] = &["sheet", "range"];

/// The most UTF-16 code units of the URL of a link, as the documentation of
/// XlsxWriter says Excel allows.
const MAX_URL: usize = 2_079;

/// The most UTF-16 code units of the tooltip of a link (MS-OI29500 on
/// §18.3.1.47).
const MAX_TOOLTIP: usize = 255;

/// The schemes of a link that the engine's own verification admits.
const SCHEMES: [&str; 3] = ["http://", "https://", "mailto:"];

/// Characters that are in no URL as they are (RFC 3986 §2): a caller writes them
/// percent-encoded.
const TO_ENCODE: [char; 8] = ['<', '>', '"', '\\', '^', '{', '}', '`'];

/// A `hyperlink` op.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) struct HyperlinkOp {
    pub(in super::super) range: CellRange,
    pub(in super::super) to: Destination,
    pub(in super::super) tooltip: Option<String>,
}

/// Where a link goes, as its op writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) enum Destination {
    /// A URL that [`url`] checked.
    Url(String),
    /// A cell or a range of the sheet of this name.
    Cells { sheet: String, range: CellRange },
    /// The defined name of this name.
    Name(String),
}

/// `hyperlink`.
pub(super) fn read(root: &Object<'_>) -> Result<ContentOp, OpFault> {
    Ok(ContentOp::Hyperlink(HyperlinkOp {
        range: range(root, text(root, "range")?)?,
        to: destination(root)?,
        tooltip: tooltip(root)?,
    }))
}

/// The cell or the range that `text`, the value of `range` in `object`, is.
fn range(object: &Object<'_>, text: &str) -> Result<CellRange, OpFault> {
    let fault = || OpFault::at(OpReason::NotRange, &object.child("range"), "");
    CellRange::parse(text).map_err(|_| fault())
}

/// The one destination the op gives.
fn destination(root: &Object<'_>) -> Result<Destination, OpFault> {
    let given = DESTINATIONS.iter().filter(|key| root.get(key).is_some());
    if given.count() > 1 {
        let hint = "url, target or definedName";
        return Err(OpFault::at(OpReason::DestinationsTooMany, "", hint));
    }
    if let Some(target) = root.object("target")? {
        return cells(&target);
    }
    if let Some(name) = root.string("definedName")? {
        return Ok(Destination::Name(name.to_owned()));
    }
    let url = text(root, "url")?;
    check_url(url, &root.child("url"))?;
    Ok(Destination::Url(url.to_owned()))
}

/// The cells `target` names: `A1` of its sheet when it gives no range.
fn cells(target: &Object<'_>) -> Result<Destination, OpFault> {
    target.only(TARGET_KEYS)?;
    let sheet = text(target, "sheet")?.to_owned();
    let range = range(target, target.string("range")?.unwrap_or("A1"))?;
    Ok(Destination::Cells { sheet, range })
}

/// Checks that `url`, the value at `pointer`, is one a link can hold: its
/// length, then the rules of `url_invalid` in their order.
fn check_url(url: &str, pointer: &str) -> Result<(), OpFault> {
    length(url, MAX_URL, pointer)?;
    let after = SCHEMES.iter().find_map(|scheme| {
        let head = url.get(..scheme.len())?;
        let after = url.get(scheme.len()..)?;
        head.eq_ignore_ascii_case(scheme).then_some(after)
    });
    // What is after the `#` is not in the target of the link.
    let empty = after.is_none_or(|after| after.is_empty() || after.starts_with('#'));
    let blank = |c: char| c.is_whitespace() || c.is_control() || !is_xml_char(c);
    let faults = [
        (empty, "http://, https:// or mailto: and something after it"),
        (url.contains(blank), "no white space or control characters"),
        (
            url.contains(TO_ENCODE),
            r#"< > " \ ^ { } and the backtick percent-encoded"#,
        ),
        (url.matches('#').count() > 1, "at most one #"),
    ];
    let broken = faults.iter().find(|(broken, _)| *broken);
    broken.map_or(Ok(()), |(_, hint)| {
        Err(OpFault::at(OpReason::UrlInvalid, pointer, hint))
    })
}

/// The `tooltip`, if the op gives one.
fn tooltip(root: &Object<'_>) -> Result<Option<String>, OpFault> {
    let Some(tooltip) = root.string("tooltip")? else {
        return Ok(None);
    };
    let pointer = root.child("tooltip");
    length(tooltip, MAX_TOOLTIP, &pointer)?;
    if tooltip.contains(|c: char| c.is_control() || !is_xml_char(c)) {
        let hint = "no control characters";
        return Err(OpFault::at(OpReason::OutOfRange, &pointer, hint));
    }
    Ok(Some(tooltip.to_owned()))
}

/// Checks that `text`, the value at `pointer`, has 1 to `most` UTF-16 code
/// units.
fn length(text: &str, most: usize, pointer: &str) -> Result<(), OpFault> {
    if (1..=most).contains(&text.encode_utf16().count()) {
        return Ok(());
    }
    let hint = format!("1 to {most} UTF-16 code units");
    Err(OpFault::at(OpReason::OutOfRange, pointer, &hint))
}

#[cfg(test)]
mod tests;
