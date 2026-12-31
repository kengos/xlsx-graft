//! What every command that reads a workbook shares: opening it with the
//! same limits.

use crate::CliError;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::Limits;
use xlsx_graft_read::{Book, ReadLimits};
use xlsx_graft_spool::TempFiles;

/// The workbook at `path`; `None` when it is no workbook, which
/// `diagnostics` then says why.
pub(crate) fn open(
    path: &Path,
    diagnostics: &mut Diagnostics,
) -> Result<Option<Book<BufReader<File>>>, CliError> {
    let file = File::open(path).map_err(|source| CliError::Open {
        path: path.to_owned(),
        source,
    })?;
    Ok(Book::open(
        BufReader::new(file),
        &Limits::default(),
        &ReadLimits::default(),
        &mut TempFiles::new(),
        diagnostics,
    )?)
}
