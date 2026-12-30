//! Opening, the same way for each function of the host: the file a path
//! names, and the workbook a reader holds.

use crate::policy::limits::HostLimits;
use crate::report::Failure;
use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::PackageError;
use xlsx_graft_read::{Book, ReadError, Refusal};
use xlsx_graft_spool::SpoolFactory;

/// Opens the file at `path` for reading.
///
/// A path that is not a regular file (a directory, a named pipe, a device; a
/// link is followed) is not opened at all, so that opening it cannot block.
///
/// # Errors
///
/// An `io` [`Failure`] when `path` is not a regular file or cannot be
/// opened.
pub(crate) fn open_regular(path: &Path) -> Result<BufReader<File>, Failure> {
    let opened = match std::fs::metadata(path) {
        Ok(metadata) if !metadata.is_file() => {
            let message = format!("{} is not a regular file", path.display());
            return Err(Failure::io(message));
        }
        Ok(_) => File::open(path),
        Err(error) => Err(error),
    };
    match opened {
        Ok(file) => Ok(BufReader::new(file)),
        Err(error) => {
            let message = format!("{} could not be opened: {error}", path.display());
            Err(Failure::io(message))
        }
    }
}

/// Opens the workbook `reader` holds under `limits`, pushing each problem
/// found to `diagnostics`; a large shared strings table moves to a spool of
/// `spools`.
///
/// # Errors
///
/// A `workbook_unreadable` [`Failure`] when the workbook cannot be read
/// (`diagnostics` says why), and an `io` one when `reader` or a spool fails.
pub(crate) fn open_book<R: Read + Seek>(
    reader: R,
    limits: &HostLimits,
    spools: &mut dyn SpoolFactory,
    diagnostics: &mut Diagnostics,
) -> Result<Book<R>, Failure> {
    let opened = Book::open(
        reader,
        &limits.verify.package,
        &limits.read_limits(),
        spools,
        diagnostics,
    );
    match opened {
        Ok(Some(book)) => Ok(book),
        Ok(None) => Err(unreadable()),
        Err(error) => Err(failed(error)),
    }
}

/// The `workbook_unreadable` failure of a workbook that cannot be read.
pub(crate) fn unreadable() -> Failure {
    let refusal = Refusal::WorkbookUnreadable;
    Failure::new(refusal.code(), refusal.to_string())
}

/// The `io` failure of the host that `error` is.
pub(crate) fn failed(error: ReadError) -> Failure {
    match error {
        ReadError::Package(PackageError::Io(error)) => {
            Failure::io(format!("the package could not be read: {error}"))
        }
        ReadError::Spool(error) => Failure::io(format!(
            "the shared strings could not be moved to a temporary file: {error}"
        )),
    }
}
