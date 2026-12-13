use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Confirmed,
    Supported,
    Recommended,
    Unsupported,
    Unknown,
    Untested,
    NotApplicable,
    Error,
    Classical,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Finding {
    pub state: State,
    pub detail: String,
    pub algorithms: Vec<String>,
}
impl Finding {
    pub fn new(state: State, detail: impl Into<String>, algorithms: Vec<String>) -> Self {
        Self {
            state,
            detail: detail.into(),
            algorithms,
        }
    }
    pub fn unknown(detail: impl Into<String>) -> Self {
        Self::new(State::Unknown, detail, vec![])
    }
    pub fn untested() -> Self {
        Self::new(State::Untested, "未診断", vec![])
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BrowserCheck {
    pub pqc: Finding,
    pub ech: Finding,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Assessment {
    pub support: Finding,
    pub configuration: Finding,
    pub connection: Finding,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Diagnostic {
    pub id: String,
    pub name: String,
    pub version: String,
    pub support: Finding,
    pub configuration: Finding,
    pub connection: Finding,
    pub notes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ech: Option<Assessment>,
}
impl Diagnostic {
    pub fn new(id: &str, name: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            version: String::new(),
            support: Finding::untested(),
            configuration: Finding::untested(),
            connection: Finding::untested(),
            notes: vec![],
            ech: None,
        }
    }
}
#[derive(Debug, Serialize)]
pub struct System {
    pub os: String,
    pub version: String,
    pub build: String,
    pub arch: String,
    pub administrator: String,
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub system: System,
    pub tls: Diagnostic,
    pub ssh: Diagnostic,
    pub browsers: Vec<Diagnostic>,
}

#[derive(Debug, Serialize)]
pub struct DesktopReport {
    pub system: System,
    pub tls: Diagnostic,
    pub browsers: Vec<Diagnostic>,
}
