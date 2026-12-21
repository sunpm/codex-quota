use crate::{query_usage, usage_query::Filter};
use chrono::{DateTime, SecondsFormat};
use quota_core::{usage_cost, usage_record};
use rusqlite::{params_from_iter, Connection};
use std::{
    fs::File,
    io::{self, Seek, Write},
    path::Path,
};
use tauri::{AppHandle, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub async fn save_usage_csv(
    app: AppHandle,
    window: WebviewWindow,
    filter: Filter,
) -> Result<bool, String> {
    // 保存面板可能长时间保持打开。在此之前固定内容并结束 WAL 读事务。
    let source = query_usage(&app, move |db, _| {
        Ok(write_csv(db, &filter).map_err(|error| format!("无法保存 CSV 文件：{error}")))
    })
    .await??;
    save_export(window, source, "csv").await
}

#[tauri::command]
pub async fn save_usage_png(
    window: WebviewWindow,
    request: tauri::ipc::Request<'_>,
) -> Result<bool, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("PNG".into());
    };
    save_export(window, io::Cursor::new(bytes.clone()), "png").await
}

async fn save_export(
    window: WebviewWindow,
    mut source: impl io::Read + Send + 'static,
    extension: &'static str,
) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let format = extension.to_uppercase();
        let selection = window
            .dialog()
            .file()
            .set_parent(&window)
            .add_filter(&format, &[extension])
            .set_file_name(format!("codex-quota-usage.{extension}"))
            .blocking_save_file();
        let Some(selection) = selection else {
            return Ok(false);
        };
        let path = selection.into_path().map_err(|error| error.to_string())?;
        save_file(&path, &mut source).map_err(|error| format!("无法保存 {format} 文件：{error}"))?;
        Ok(true)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn save_file(path: &Path, source: &mut impl io::Read) -> io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    io::copy(source, &mut file)?;
    file.persist(path)?;
    Ok(())
}

fn write_csv(db: &Connection, filter: &Filter) -> Result<File, Box<dyn std::error::Error>> {
    let mut file = tempfile::tempfile()?;
    let mut out = io::BufWriter::new(&mut file);
    write!(out, "\u{feff}timestamp,service,model,service_tier,tier_source,input_tokens,output_tokens,cached_tokens,cache_write_tokens,total_known_tokens,cost_usd,first_token_seconds,speed_basis,output_tokens_per_second\r\n")?;
    let (sql, args) = filter.export_query();
    let mut statement = db.prepare(&sql)?;
    let mut rows = statement.query(params_from_iter(&args))?;
    while let Some(row) = rows.next()? {
        let r = usage_record(row)?;
        let cost = usage_cost(row, 20)?;
        let date = DateTime::from_timestamp_millis((r.date * 1000.0) as i64)
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?
            .to_rfc3339_opts(SecondsFormat::Millis, true);
        let (level, source) = if r.service == "antigravity" {
            ("", "not_applicable")
        } else if r.service_tier_reported == Some(true) && !r.service_tier.is_empty() {
            (r.service_tier.as_str(), "reported")
        } else if matches!(
            r.service_tier.to_ascii_lowercase().as_str(),
            "standard" | "default" | "auto"
        ) {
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
        write!(out, ",")?;
        if let Some(first) = r.estimated_first_token {
            write!(out, "{first}")?;
        }
        let basis = if filter.after_first == Some(true) {
            "after_first"
        } else {
            "end_to_end"
        };
        write!(out, ",{basis},")?;
        if let Some(speed) = row.get::<_, Option<f64>>("measured_speed")? {
            write!(out, "{speed}")?;
        }
        write!(out, "\r\n")?;
    }
    out.flush()?;
    drop(out);
    file.rewind()?;
    Ok(file)
}
