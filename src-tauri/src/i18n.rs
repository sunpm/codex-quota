use quota_core::Language;
use serde::{Serialize, Serializer};
use std::{collections::HashMap, sync::LazyLock};

static ENGLISH_MESSAGES: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../src/locales/backend.json"))
        .expect("invalid backend message catalog")
});

#[derive(Clone, Debug)]
pub struct QuotaError {
    message: String,
    argument: Option<(&'static str, String)>,
}

impl From<&str> for QuotaError {
    fn from(message: &str) -> Self {
        Self {
            message: message.into(),
            argument: None,
        }
    }
}

impl QuotaError {
    pub fn with_argument(template: &str, placeholder: &'static str, value: impl ToString) -> Self {
        Self {
            message: template.into(),
            argument: Some((placeholder, value.to_string())),
        }
    }

    pub fn text(&self, language: Language) -> String {
        let template = match language {
            Language::Chinese => &self.message,
            Language::English => ENGLISH_MESSAGES.get(&self.message).unwrap_or(&self.message),
        };
        match &self.argument {
            Some((placeholder, value)) => template.replace(placeholder, value),
            None => template.clone(),
        }
    }

    pub fn tray_text(&self, language: Language, retry_seconds: Option<u64>) -> String {
        let message = self.text(language);
        match retry_seconds {
            Some(seconds) => quota_core::localized_format!(
                language,
                "{message} {seconds} 秒后重试。",
                "{message} Retrying in {seconds}s."
            ),
            None => message,
        }
    }
}

// The webview localizes snapshot messages at display time, including readings already on screen.
impl Serialize for QuotaError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text(Language::Chinese))
    }
}
