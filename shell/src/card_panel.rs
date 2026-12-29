pub use greninja_ui::card_panel::*;
use serde_json::{Value, json};
/// Résultat contractuel renvoyé par `greninja picker`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerResult {
    Selected(String),
    Cancelled,
}

impl PickerResult {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Selected(id) => json!({ "selected": id }),
            Self::Cancelled => json!({ "cancelled": true }),
        }
    }

    pub fn from_json(value: &Value) -> Result<Self, String> {
        if let Some(id) = value.get("selected").and_then(Value::as_str) {
            return Ok(Self::Selected(id.to_owned()));
        }
        if value.get("cancelled").and_then(Value::as_bool) == Some(true) {
            return Ok(Self::Cancelled);
        }
        Err("Réponse picker invalide".into())
    }
}
