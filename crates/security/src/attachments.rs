use domain::{DomainError, DomainResult};
use std::path::Path;

pub const DEFAULT_MAX_ATTACHMENT_BYTES: u64 = 15 * 1024 * 1024; // 15 MB

const ALLOWED_EXTENSIONS: &[&str] = &[
    "pdf", "png", "jpg", "jpeg", "webp", "gif", "txt", "csv", "md", "docx", "xlsx", "pptx", "mp4",
    "mov",
];

pub fn validate_attachment(filename: &str, size_bytes: u64, max_bytes: u64) -> DomainResult<String> {
    if size_bytes == 0 {
        return Err(DomainError::Validation("attachment file is empty".into()));
    }
    if size_bytes > max_bytes {
        return Err(DomainError::Security(format!(
            "attachment '{}' ({} bytes) exceeds limit of {} bytes",
            filename, size_bytes, max_bytes
        )));
    }
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .ok_or_else(|| DomainError::Security("attachment missing file extension".into()))?;

    if !ALLOWED_EXTENSIONS.contains(&ext.as_str()) {
        return Err(DomainError::Security(format!(
            "attachment extension '.{ext}' is not allowed"
        )));
    }

    let mime = mime_guess::from_ext(&ext).first_or_octet_stream();
    Ok(mime.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_extension_and_size_limits() {
        assert_eq!(
            validate_attachment("proposal.pdf", 1024, DEFAULT_MAX_ATTACHMENT_BYTES).unwrap(),
            "application/pdf"
        );
        assert!(validate_attachment("malware.sh", 128, DEFAULT_MAX_ATTACHMENT_BYTES).is_err());
        assert!(validate_attachment("huge.pdf", 20 * 1024 * 1024, DEFAULT_MAX_ATTACHMENT_BYTES).is_err());
    }
}
