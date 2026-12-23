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
}

pub fn quota_error_text(
    error: Option<&QuotaError>,
    retry: Option<crate::state::QuotaRetry>,
    language: Language,
) -> Option<String> {
    let Some(retry) = retry else { return error.map(|e| e.text(language)) };
    let date = chrono::DateTime::from_timestamp(retry.at.ceil() as i64, 0)?.with_timezone(&chrono::Local);
    let format = if date.date_naive() == chrono::Local::now().date_naive() {
        "%H:%M:%S"
    } else {
        language.text("%m-%d %H:%M:%S", "%b %-d %H:%M:%S")
    };
    let time = date.format(format);
    if retry.limited {
        Some(quota_core::localized_format!(language, "请求过于频繁，{time} 可再次刷新。", "Too many requests. Refresh again at {time}."))
    } else {
        let message = error?.text(language);
        Some(quota_core::localized_format!(language, "{message} {time} 自动重试。", "{message} Retrying at {time}."))
    }
}

// The webview localizes snapshot messages at display time, including readings already on screen.
impl Serialize for QuotaError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text(Language::Chinese))
    }
}
