//! User preference for terminal actions on AI chat code blocks.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, de};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ChatTerminalActions {
    Off,
    InsertOnly,
    #[default]
    InsertAndRun,
}

impl ChatTerminalActions {
    pub(super) const ALL: [Self; 3] = [Self::Off, Self::InsertOnly, Self::InsertAndRun];

    pub(super) fn from_id(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "off" => Some(Self::Off),
            "insert_only" => Some(Self::InsertOnly),
            "insert_and_run" => Some(Self::InsertAndRun),
            _ => None,
        }
    }

    pub(super) fn deserialize_suggestion<'de, D>(deserializer: D) -> Result<Option<Self>, D::Error>
    where
        D: Deserializer<'de>,
    {
        Option::<String>::deserialize(deserializer)?
            .map(|value| {
                Self::from_id(&value)
                    .ok_or_else(|| de::Error::custom("Invalid imported Java chat terminal action"))
            })
            .transpose()
    }

    pub(crate) fn allows_insert(self) -> bool {
        self != Self::Off
    }

    pub(crate) fn allows_run(self) -> bool {
        self == Self::InsertAndRun
    }
}

impl<'de> Deserialize<'de> for ChatTerminalActions {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Option::<String>::deserialize(deserializer)?;
        Ok(value.as_deref().and_then(Self::from_id).unwrap_or_default())
    }
}

impl fmt::Display for ChatTerminalActions {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Off => "Off (copy and save only)",
            Self::InsertOnly => "Insert only",
            Self::InsertAndRun => "Insert and Run",
        })
    }
}
