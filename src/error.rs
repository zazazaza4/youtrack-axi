use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    Runtime {
        message: String,
        help: Option<String>,
    },
    Usage {
        message: String,
        help: Option<String>,
    },
    NotFound(String),
}

impl AppError {
    pub fn runtime(message: impl Into<String>, help: Option<&str>) -> Self {
        Self::Runtime {
            message: message.into(),
            help: help.map(ToOwned::to_owned),
        }
    }

    pub fn usage(message: impl Into<String>, help: Option<&str>) -> Self {
        Self::Usage {
            message: message.into(),
            help: help.map(ToOwned::to_owned),
        }
    }

    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Usage { .. } => 2,
            Self::Runtime { .. } | Self::NotFound(_) => 1,
        }
    }

    pub fn format_toon(&self) -> String {
        match self {
            Self::Runtime { message, help } | Self::Usage { message, help } => {
                if let Some(h) = help {
                    format!("error: {message}\nhelp: {h}")
                } else {
                    format!("error: {message}")
                }
            }
            Self::NotFound(path) => format!("error: not found: {path}"),
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_toon())
    }
}

impl std::error::Error for AppError {}
