use std::{io::Write, path::Path};
use tauri::WebviewWindow;
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub async fn save_usage_csv(window: WebviewWindow, contents: String) -> Result<bool, String> {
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
        write_csv(&path, contents.as_bytes()).map_err(|error| format!("无法保存 CSV 文件：{error}"))?;
        Ok(true)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn write_csv(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    file.write_all(contents)?;
    file.persist(path)?;
    Ok(())
}
