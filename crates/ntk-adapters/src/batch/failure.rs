use ntk_core::EvaluationStatus;
use serde::{Deserialize, Serialize};
use std::fmt;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FailureCode {
    Succeeded,
    NonConverged,
    Timeout,
    OutOfMemory,
    InvalidGeometry,
    InvalidInput,
    ExportFailed,
    LicenseError,
    LaunchFailed,
    Cancelled,
    UnknownError,
}
impl From<EvaluationStatus> for FailureCode {
    fn from(status: EvaluationStatus) -> Self {
        use EvaluationStatus as S;
        match status {
            S::Succeeded => Self::Succeeded,
            S::Failed | S::UnknownError => Self::UnknownError,
            S::TimedOut => Self::Timeout,
            S::Cancelled => Self::Cancelled,
            S::NonConverged => Self::NonConverged,
            S::OutOfMemory => Self::OutOfMemory,
            S::InvalidGeometry => Self::InvalidGeometry,
            S::InvalidInput => Self::InvalidInput,
            S::ExportFailed => Self::ExportFailed,
            S::LicenseError => Self::LicenseError,
            S::LaunchFailed => Self::LaunchFailed,
        }
    }
}
#[derive(Debug)]
pub struct ExecutionFailure {
    pub status: FailureCode,
    pub message: String,
}
impl ExecutionFailure {
    pub fn new(status: FailureCode, message: impl fmt::Display) -> Self {
        Self {
            status,
            message: message.to_string(),
        }
    }
    pub fn code(error: &anyhow::Error) -> FailureCode {
        error
            .downcast_ref::<Self>()
            .map_or(FailureCode::UnknownError, |e| e.status)
    }
}
impl fmt::Display for ExecutionFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.status, self.message)
    }
}
impl std::error::Error for ExecutionFailure {}
