//! [`scanned`]: a part of the package read as a stream, for what an edit needs
//! to know of it.

use crate::WriteError;
use std::io::{BufRead, BufReader, Read, Seek};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::Package;
use xlsx_graft_xml::{XmlLimits, XmlStreamError, XmlStreamReader};

/// The reader of a part that is streamed from its zip entry.
pub(crate) type PartReader<'a> = XmlStreamReader<&'a mut dyn BufRead>;

/// What `scan` makes of the part at `index` of `package`, read as a stream under
/// `limits`. `None` when `scan` says so, when the XML is refused, and when the
/// zip entry is damaged (the diagnostic the zip reader pushes for that is not
/// kept).
///
/// # Errors
///
/// [`WriteError::Io`] for a failure of the host.
pub(crate) fn scanned<R: Read + Seek, T>(
    package: &mut Package<R>,
    index: usize,
    limits: &XmlLimits,
    scan: impl FnOnce(&mut PartReader<'_>) -> Result<Option<T>, XmlStreamError>,
) -> Result<Option<T>, WriteError> {
    let mut diagnostics = Diagnostics::new();
    let Some(entry) = package.open_part(index, &mut diagnostics)? else {
        return Ok(None);
    };
    let mut entry = BufReader::new(entry);
    let error = match scan(&mut XmlStreamReader::new(&mut entry, limits)) {
        Ok(scanned) => return Ok(scanned),
        Err(XmlStreamError::Invalid(_)) => return Ok(None),
        Err(error) => error,
    };
    // A failure of the zip reader that refused the entry has its diagnostic
    // already; any other is one of the host.
    let stopped = entry.get_ref().is_stopped();
    if stopped { Ok(None) } else { Err(error.into()) }
}
