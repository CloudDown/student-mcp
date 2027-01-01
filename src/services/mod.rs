pub(crate) mod accounts;
pub(crate) mod brightspace;
pub(crate) mod canvas;
pub(crate) mod date;
mod download;
pub(crate) mod ecoledirecte;
pub(crate) mod moodle;
pub(crate) mod omnivox;
pub(crate) mod pronote;
mod route;
pub(crate) mod write_response;

/// The same lowercase IDs are used in account settings and saved browser profiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Service {
    Moodle,
    Omnivox,
    Brightspace,
    Canvas,
    EcoleDirecte,
    Pronote,
}

impl Service {
    // Keep the historical order in discovery, instructions and student_status.
    pub(crate) const ALL: [Self; 6] = [
        Self::Moodle,
        Self::Omnivox,
        Self::Brightspace,
        Self::Canvas,
        Self::EcoleDirecte,
        Self::Pronote,
    ];

    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|service| service.id() == id)
    }

    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Moodle => "moodle",
            Self::Omnivox => "omnivox",
            Self::Brightspace => "brightspace",
            Self::Canvas => "canvas",
            Self::EcoleDirecte => "ecoledirecte",
            Self::Pronote => "pronote",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Moodle => "Moodle",
            Self::Omnivox => "Omnivox",
            Self::Brightspace => "Brightspace",
            Self::Canvas => "Canvas",
            Self::EcoleDirecte => "EcoleDirecte",
            Self::Pronote => "Pronote",
        }
    }
}
