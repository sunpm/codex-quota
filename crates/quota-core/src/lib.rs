mod announcements;
mod language;
mod antigravity;
mod antigravity_ide;
mod antigravity_usage;
mod pricing;
mod official_pricing;
mod project;
mod quota;
mod quota_log;
mod usage;
mod usage_db;

pub use announcements::*;
pub use language::Language;
pub use antigravity::*;
pub use antigravity_ide::read_antigravity_ide_quota;
pub use pricing::*;
pub use official_pricing::*;
pub use quota::*;
pub use quota_log::*;
pub use rust_decimal::Decimal;
pub use usage::*;
pub use usage_db::{
    open as open_usage_db, open_reader as open_usage_reader, reprice, usage_cost, usage_record,
    usage_prices,
};

pub const SWIFT_EPOCH_OFFSET: f64 = 978_307_200.0;

pub fn is_anthropic_model(name: &str) -> bool {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|part| part.eq_ignore_ascii_case("claude") || part.eq_ignore_ascii_case("anthropic"))
}

pub fn parse_timestamp(value: &str) -> Option<f64> {
    chrono::DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|date| {
            date.timestamp() as f64 + f64::from(date.timestamp_subsec_nanos()) / 1_000_000_000.0
        })
}

pub fn write_json_atomic(
    path: &std::path::Path,
    value: &impl serde::Serialize,
) -> Result<(), String> {
    let parent = path.parent().ok_or("保存目录无效")?;
    std::fs::create_dir_all(parent).map_err(|_| "无法创建保存目录")?;
    let mut file = tempfile::NamedTempFile::new_in(parent)
        .map_err(|error| format!("无法创建保存文件：{error}"))?;
    {
        use std::io::{BufWriter, Write};
        let mut writer = BufWriter::new(file.as_file_mut());
        serde_json::to_writer(&mut writer, value)
            .map_err(|error| format!("无法写入保存文件：{error}"))?;
        writer.flush().map_err(|error| format!("无法写入保存文件：{error}"))?;
    }
    file.persist(path)
        .map_err(|error| format!("无法替换保存文件：{}", error.error))?;
    Ok(())
}
