//! Errors of the application layer. They carry stable codes and never user data
//! (NFR-SECURITY 9).

/// An error of a command or query.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// The storage layer failed; `code` is its stable error code.
    #[error("storage error ({code})")]
    Store { code: &'static str },
    #[error("the system's random source failed")]
    RandomSource,
}

impl AppError {
    /// Stable error code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            AppError::Store { code } => code,
            AppError::RandomSource => "app.random_source",
        }
    }
}
