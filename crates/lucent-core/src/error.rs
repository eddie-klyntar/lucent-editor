use std::fmt;

#[derive(Debug)]
pub enum LucentError {
    Io(String),
    NotFound(String),
    NotAFile(String),
    IsADirectory(String),
    ClassifiedBinary,
    Unrepresentable { count: usize, line: usize, col: usize, encoding: String },
    Conflict { path: String },
    ReadOnly(String),
    InvalidArgument(String),
    Cancelled,
}

impl fmt::Display for LucentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(m) => write!(f, "I/O error: {m}"),
            Self::NotFound(p) => write!(f, "File not found: {p}"),
            Self::NotAFile(p) => write!(f, "Not an ordinary file: {p}"),
            Self::IsADirectory(p) => write!(f, "Path is a directory: {p}"),
            Self::ClassifiedBinary => write!(f, "File content is binary; refused to decode as text"),
            Self::Unrepresentable { count, line, col, encoding } => write!(
                f, "{count} character(s) cannot be represented in {encoding} (first at line {line}, column {col})"),
            Self::Conflict { path } => write!(f, "File changed on disk since it was opened: {path}"),
            Self::ReadOnly(p) => write!(f, "File is read-only: {p}"),
            Self::InvalidArgument(m) => write!(f, "Invalid request: {m}"),
            Self::Cancelled => write!(f, "Operation cancelled"),
        }
    }
}

impl std::error::Error for LucentError {}

impl From<std::io::Error> for LucentError {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::NotFound => Self::NotFound(e.to_string()),
            std::io::ErrorKind::PermissionDenied => Self::ReadOnly(e.to_string()),
            _ => Self::Io(e.to_string()),
        }
    }
}

impl serde::Serialize for LucentError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let (kind, extra): (&str, Option<serde_json::Value>) = match self {
            Self::Io(_) => ("io", None),
            Self::NotFound(_) => ("notFound", None),
            Self::NotAFile(_) => ("notAFile", None),
            Self::IsADirectory(_) => ("isADirectory", None),
            Self::ClassifiedBinary => ("classifiedBinary", None),
            Self::Unrepresentable { count, line, col, encoding } => (
                "unrepresentable",
                Some(serde_json::json!({ "count": count, "line": line, "col": col, "encoding": encoding })),
            ),
            Self::Conflict { path } => ("conflict", Some(serde_json::json!({ "path": path }))),
            Self::ReadOnly(_) => ("readOnly", None),
            Self::InvalidArgument(_) => ("invalidArgument", None),
            Self::Cancelled => ("cancelled", None),
        };
        let mut m = s.serialize_map(Some(if extra.is_some() { 3 } else { 2 }))?;
        m.serialize_entry("kind", kind)?;
        m.serialize_entry("message", &self.to_string())?;
        if let Some(v) = extra { m.serialize_entry("detail", &v)?; }
        m.end()
    }
}
