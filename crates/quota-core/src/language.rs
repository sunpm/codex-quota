use serde::Serialize;

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Language {
    #[serde(rename = "zh-CN")]
    Chinese,
    #[serde(rename = "en")]
    English,
}

impl Language {
    pub fn text<'a>(self, chinese: &'a str, english: &'a str) -> &'a str {
        match self {
            Self::Chinese => chinese,
            Self::English => english,
        }
    }
}

#[macro_export]
macro_rules! localized_format {
    ($language:expr, $chinese:literal, $english:literal $(, $value:expr)* $(,)?) => {
        match $language {
            $crate::Language::Chinese => format!($chinese $(, $value)*),
            $crate::Language::English => format!($english $(, $value)*),
        }
    };
}
