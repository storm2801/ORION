use thiserror::Error;

/// Every recoverable failure in the ORION engine.
#[derive(Error, Debug)]
pub enum OrionError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("image decode error: {0}")]
    Image(#[from] image::ImageError),
    #[error("unsupported source: {0}")]
    Unsupported(String),
    #[error("render error: {0}")]
    Render(String),
    #[error("render cancelled")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, OrionError>;
