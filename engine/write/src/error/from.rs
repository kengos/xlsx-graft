//! What a [`WriteError`] is made from: the errors of the package reader, of an
//! [`io::Error`] that may carry one, and of the XML stream.

use super::WriteError;
use std::io;
use xlsx_graft_package::PackageError;
use xlsx_graft_xml::XmlStreamError;

impl From<PackageError> for WriteError {
    fn from(error: PackageError) -> Self {
        let PackageError::Io(error) = error;
        Self::from(error)
    }
}

impl From<io::Error> for WriteError {
    /// The [`WriteError`] that `error` carries, when it carries one (as the
    /// errors of [`DeflateWriter`](crate::DeflateWriter)'s `write` do); any
    /// other [`io::Error`] as [`WriteError::Io`].
    fn from(error: io::Error) -> Self {
        match error.downcast::<Self>() {
            Ok(carried) => carried,
            Err(error) => Self::Io(error),
        }
    }
}

impl From<XmlStreamError> for WriteError {
    /// [`WriteError::Invalid`] for an XML problem of the part, so a
    /// rewriter can pass it on with `?`; for a failure of the reader or
    /// writer underneath, what [`WriteError::from`] makes of its
    /// [`io::Error`].
    fn from(error: XmlStreamError) -> Self {
        match error {
            XmlStreamError::Invalid(diagnostic) => Self::Invalid(diagnostic),
            XmlStreamError::Io(error) => Self::from(error),
        }
    }
}
