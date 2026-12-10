use crate::{
    controller,
    usage_query::{tier, Filter},
};
use chrono::{DateTime, SecondsFormat};
use std::{io::Write, path::Path};
use tauri::{AppHandle, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub async fn save_usage_csv(
    app: AppHandle,
    window: WebviewWindow,
    filter: Filter,
) -> Result<bool, String> {
    let data = controller(&app).store.lock().unwrap().usage_details.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let selection = window
            .dialog()
            .file()
            .set_parent(&window)
            .add_filter("CSV", &["csv"])
            .set_file_name("codex-quota-usage.csv")
            .blocking_save_file();
        let Some(selection) = selection else {
            return Ok(false);
        };
        let path = selection.into_path().map_err(|error| error.to_string())?;
        write_csv(&path, &filter, &data).map_err(|error| format!("无法保存 CSV 文件：{error}"))?;
        Ok(true)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn write_csv(
    path: &Path,
    filter: &Filter,
    data: &crate::state::UsageDetails,
) -> std::io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    let mut out = std::io::BufWriter::new(&mut file);
    write!(out, "\u{feff}timestamp,service,model,service_tier,tier_source,input_tokens,output_tokens,cached_tokens,cache_write_tokens,total_known_tokens,cost_usd\r\n")?;
    for (r, cost) in filter.export_rows(data) {
        let date = DateTime::from_timestamp_millis((r.date * 1000.0) as i64)
            .ok_or(std::io::ErrorKind::InvalidData)?
            .to_rfc3339_opts(SecondsFormat::Millis, true);
        let (level, source) = if r.service == "antigravity" {
            ("", "not_applicable")
        } else if r.service_tier_reported == Some(true) && !r.service_tier.is_empty() {
            (r.service_tier.as_str(), "reported")
        } else if tier(r) == "Standard" {
            (r.service_tier.as_str(), "estimated")
        } else {
            (r.service_tier.as_str(), "unknown")
        };
        for field in [date.as_str(), &r.service, &r.model, level, source] {
            if field.contains([',', '"', '\r', '\n']) {
                write!(out, "\"{}\",", field.replace('"', "\"\""))?;
            } else {
                write!(out, "{field},")?;
            }
        }
        let t = &r.tokens;
        let counts = [
            (t.input_reported != Some(false)).then_some(t.input),
            (t.output_reported != Some(false)).then_some(t.output),
            (t.cached_reported != Some(false)).then_some(t.cached),
            t.reported_cache_write(),
        ];
        let total = counts.iter().flatten().copied().reduce(|a, b| a + b);
        for n in counts.into_iter().chain([total]) {
            if let Some(n) = n {
                write!(out, "{n}")?;
            }
            write!(out, ",")?;
        }
        if let Some(value) = cost {
            if value.is_zero() {
                write!(out, "0")?;
            } else {
                write!(out, "{value}")?;
            }
        }
        write!(out, "\r\n")?;
    }
    out.flush()?;
    drop(out);
    file.persist(path)?;
    Ok(())
}
