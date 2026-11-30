use std::{fs, io, path::Path};

pub const BUNDLE_ID: &str = "local.codexquota.app";
const OLD_BUNDLE_ID: &str = "local.codexquotadock.app";

/// Tauri 在应用 setup 之前创建 WebView，此时必须已经导入旧偏好。
pub fn import_webview_settings(identifier: &str) -> io::Result<()> {
    if identifier != BUNDLE_ID || std::env::var_os("CODEX_QUOTA_PREVIEW").is_some() {
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    let (root, stores) = {
        if !crate::notifications::is_bundled() {
            return Ok(());
        }
        (
            dirs::home_dir().map(|home| home.join("Library/WebKit")),
            &["WebsiteData/Default", "WebsiteData/LocalStorage"][..],
        )
    };
    #[cfg(windows)]
    let (root, stores) = (
        dirs::data_local_dir(),
        &["EBWebView/Default/Local Storage"][..],
    );
    let root = root.ok_or_else(|| io::Error::other("无法定位界面设置目录"))?;
    for store in stores {
        let source = root.join(OLD_BUNDLE_ID).join(store);
        let target = root.join(identifier).join(store);
        if target.try_exists()? || !source.try_exists()? {
            continue;
        }
        let parent = target.parent().unwrap();
        fs::create_dir_all(parent)?;
        let staging = tempfile::tempdir_in(parent)?;
        copy_directory(&source, staging.path())?;
        fs::rename(staging.path(), target)?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn restore_login_item(app: &tauri::AppHandle, store: &mut crate::state::Store) {
    use objc2_foundation::{ns_string, NSUserDefaults};
    use objc2_service_management::{SMAppService, SMAppServiceStatus};

    if app.config().identifier != BUNDLE_ID
        || !crate::notifications::is_bundled()
        || std::env::var_os("CODEX_QUOTA_DATA_DIR").is_some()
        || std::env::var_os("CODEX_QUOTA_PREVIEW").is_some()
        || !store.writable
    {
        return;
    }
    let defaults = NSUserDefaults::standardUserDefaults();
    let migrated = ns_string!("didMigrateLoginItem");
    if defaults.boolForKey(migrated) {
        return;
    }
    let status = unsafe { SMAppService::mainAppService().status() };
    if store.snapshot.settings.launch_at_login
        && status != SMAppServiceStatus::Enabled
        && status != SMAppServiceStatus::RequiresApproval
    {
        if let Err(error) = crate::platform::set_autostart(app, true) {
            store.snapshot.error.get_or_insert(error);
            return;
        }
    }
    defaults.setBool_forKey(true, migrated);
}

fn copy_directory(source: &Path, target: &Path) -> io::Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = target.join(entry.file_name());
        if kind.is_dir() {
            fs::create_dir(&target)?;
            copy_directory(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
