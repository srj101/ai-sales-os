use thiserror::Error;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("validation failed: {0}")]
    Validation(String),

    #[error("not found: {entity} ({id})")]
    NotFound { entity: String, id: String },

    #[error("conflict: {0}")]
    Conflict(String),

    #[error("invalid state transition from {from} to {to} for {entity}")]
    InvalidTransition {
        entity: String,
        from: String,
        to: String,
    },

    #[error("compliance blocked: {0}")]
    ComplianceBlocked(String),

    #[error("approval required or invalidated: {0}")]
    ApprovalRequired(String),

    #[error("security violation: {0}")]
    Security(String),

    #[error("reconciliation required: {0}")]
    ReconciliationRequired(String),

    #[error("external provider error: {0}")]
    Provider(String),

    #[error("storage error: {0}")]
    Storage(String),

    #[error("system paused: {0}")]
    Paused(String),
}

pub type DomainResult<T> = Result<T, DomainError>;
