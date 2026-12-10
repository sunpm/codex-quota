mod antigravity;
mod antigravity_panel;
mod client;
mod i18n;
mod monitor;
#[cfg(target_os = "macos")]
mod notifications;
mod platform;
mod session_titles;
mod state;
mod updates;
mod usage_export;
mod usage_summary;
#[cfg(any(target_os = "macos", windows))]
mod upgrade;

use monitor::{controller, Controller, UsageRead};
use state::{AppSnapshot, Settings};
use std::collections::{BTreeMap, HashSet};
use std::sync::{atomic::Ordering, Arc};
use tauri::{AppHandle, Emitter, Manager};
#[cfg(not(target_os = "macos"))]
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
fn get_snapshot(app: AppHandle) -> AppSnapshot {
    controller(&app).store.lock().unwrap().snapshot.clone()
}

#[tauri::command]
async fn get_usage_details(app: AppHandle) -> Result<tauri::ipc::Response, String> {
    let state = controller(&app);
    let details = state.store.lock().unwrap().usage_details.clone();
    serde_json::to_string(&details)
        .map(tauri::ipc::Response::new)
        .map_err(|error| error.to_string())
}

type UsageData = (Arc<Vec<Arc<quota_core::UsageRecord>>>, Arc<Vec<Option<quota_core::Decimal>>>);

fn usage_data(store: &state::Store) -> UsageData {
    let details = &store.usage_details;
    (details.records.clone(), details.costs.clone())
}

#[tauri::command]
async fn get_usage_today(app: AppHandle, service: String, from: f64, now: f64) -> usage_summary::Summary {
    let (records, costs) = usage_data(&controller(&app).store.lock().unwrap());
    usage_summary::today(&records, &costs, &service, from, now)
}

#[tauri::command]
async fn get_usage_tray(
    app: AppHandle, service: String, starts: Vec<f64>, now: f64,
) -> Result<usage_summary::TraySummary, String> {
    if starts.len() != 371 || !starts.windows(2).all(|pair| pair[0] < pair[1]) {
        return Err("无效的用量日期范围".into());
    }
    let (records, costs) = usage_data(&controller(&app).store.lock().unwrap());
    Ok(usage_summary::tray(&records, &costs, &service, &starts, now))
}

#[tauri::command]
async fn get_usage_models(app: AppHandle, service: String) -> BTreeMap<String, usage_summary::ModelUsage> {
    let (records, costs) = usage_data(&controller(&app).store.lock().unwrap());
    usage_summary::models(&records, &costs, &service)
}

#[tauri::command]
fn popover_ready(app: AppHandle) {
    platform::popover_ready(&app);
}

#[tauri::command]
fn usage_cost_detail(app: AppHandle, record_id: String) -> Result<quota_core::CostBreakdown, String> {
    let state = controller(&app);
    let store = state.store.lock().unwrap();
    let record = store.usage_details.records.iter().find(|record| record.id == record_id)
        .ok_or("这条用量记录已不在当前历史中，请刷新后重试。")?;
    Ok(quota_core::price_record_breakdown(record, &store.saved.prices()))
}

type CostTotals = BTreeMap<&'static str, quota_core::Decimal>;

fn add_costs(totals: &mut CostTotals, breakdown: quota_core::CostBreakdown) {
    for part in breakdown.components {
        if let Some(amount) = part.amount {
            let kind = if part.kind == "cacheWriteLong" { "cacheWrite" } else { part.kind };
            *totals.entry(kind).or_default() += amount;
        }
    }
}

#[tauri::command]
async fn usage_cost_totals(app: AppHandle, record_ids: HashSet<String>) -> CostTotals {
    let state = controller(&app);
    let store = state.store.lock().unwrap();
    let prices = store.saved.prices();
    let (records, costs) = usage_data(&store);
    drop(store);
    let mut totals = BTreeMap::new();
    for (record, cost) in records.iter().zip(costs.iter()) {
        if cost.is_none() || !record_ids.contains(&record.id) {
            continue;
        }
        add_costs(&mut totals, quota_core::price_record_breakdown(record, &prices));
    }
    totals
}

#[derive(serde::Serialize)]
struct UsageCosts {
    total: CostTotals,
    buckets: Vec<CostTotals>,
}

#[tauri::command]
async fn usage_cost_buckets(
    app: AppHandle,
    service: Option<String>,
    model: Option<String>,
    from: f64,
    ends: Vec<f64>,
) -> UsageCosts {
    let state = controller(&app);
    let store = state.store.lock().unwrap();
    let prices = store.saved.prices();
    let (records, costs) = usage_data(&store);
    drop(store);
    let mut buckets = vec![CostTotals::new(); ends.len()];
    let start = records.partition_point(|record| record.date < from);
    for (record, cost) in records[start..].iter().zip(&costs[start..]) {
        if cost.is_none()
            || service.as_ref().is_some_and(|s| s != &record.service)
            || model.as_ref().is_some_and(|m| m != &record.model)
        {
            continue;
        }
        // Use the chart's local-time boundaries, including partial hours and DST days.
        let index = ends.partition_point(|end| *end <= record.date);
        if let Some(bucket) = buckets.get_mut(index) {
            add_costs(bucket, quota_core::price_record_breakdown(record, &prices));
        }
    }
    let mut total = CostTotals::new();
    for bucket in &buckets {
        for (&kind, &amount) in bucket {
            *total.entry(kind).or_default() += amount;
        }
    }
    UsageCosts { total, buckets }
}

#[tauri::command]
async fn refresh_quota(app: AppHandle) -> AppSnapshot {
    tokio::join!(
        monitor::refresh_quota(&app, true),
        monitor::refresh_announcements(&app),
        monitor::refresh_antigravity(&app, false),
        monitor::refresh_antigravity_announcements(&app)
    );
    get_snapshot(app)
}

#[tauri::command]
async fn refresh_codex(app: AppHandle) -> AppSnapshot {
    monitor::refresh_quota(&app, true).await;
    get_snapshot(app)
}

#[tauri::command]
async fn refresh_antigravity(app: AppHandle) -> AppSnapshot {
    monitor::refresh_antigravity(&app, true).await;
    get_snapshot(app)
}

#[tauri::command]
async fn scan_usage(app: AppHandle, rescan: bool, service: Option<String>) -> Result<AppSnapshot, String> {
    let request = if rescan { UsageRead::Rescan(service) } else { UsageRead::Incremental };
    monitor::read_usage(&app, request).await?;
    Ok(get_snapshot(app))
}

#[tauri::command]
async fn import_antigravity_folder(
    app: AppHandle,
    window: tauri::WebviewWindow,
) -> Result<Option<quota_core::AntigravityImportResult>, String> {
    use tauri_plugin_dialog::DialogExt;
    let language = controller(&app).store.lock().unwrap().snapshot.language();
    let folder = tauri::async_runtime::spawn_blocking(move || {
        window.dialog().file().set_parent(&window).set_title(language.text(
            "选择包含 brain/、conversations/ 或会话数据库的实例目录",
            "Select the instance folder containing brain/, conversations/, or session databases",
        )).blocking_pick_folder()
    }).await.map_err(|error| error.to_string())?;
    let Some(folder) = folder else { return Ok(None) };
    let path = folder.into_path().map_err(|error| error.to_string())?;
    monitor::read_usage(&app, UsageRead::Import(path)).await
}

#[tauri::command]
async fn save_settings(app: AppHandle, settings: Settings) -> Result<AppSnapshot, String> {
    settings.validate()?;
    let state = controller(&app);
    let previous = state.store.lock().unwrap().snapshot.settings.clone();
    let antigravity_source_changed = settings.antigravity_source != previous.antigravity_source;
    if previous.launch_at_login != settings.launch_at_login {
        platform::set_autostart(&app, settings.launch_at_login)?;
    }
    let saved_result = {
        let mut store = state.store.lock().unwrap();
        let mut saved = store.saved.clone();
        settings.save_into(&mut saved.preferences);
        if settings.monitoring_enabled != previous.monitoring_enabled
            || settings.low_quota_notifications != previous.low_quota_notifications
        {
            saved.low_quota.reset_baseline();
        } else if settings.low_quota_thresholds != previous.low_quota_thresholds {
            saved.low_quota.reset_changed_thresholds(
                previous.low_quota_thresholds,
                settings.low_quota_thresholds,
            );
        }
        if settings.monitoring_enabled != previous.monitoring_enabled {
            saved.recovery.state = None;
            saved.announcements.tracker.has_baseline = false;
            if settings.monitoring_enabled {
                saved.schedule.next_attempt = 0.0;
            }
        }
        if settings.antigravity_enabled != previous.antigravity_enabled {
            saved.antigravity_announcements.tracker.has_baseline = false;
            if settings.antigravity_enabled { saved.antigravity_schedule.next_attempt = 0.0; }
        }
        if antigravity_source_changed {
            saved.antigravity_schedule.next_attempt = 0.0;
        }
        if settings.refresh_interval != previous.refresh_interval && saved.antigravity_schedule.failures == 0 {
            saved.antigravity_schedule.next_attempt = state::now() + settings.refresh_interval as f64;
        }
        if settings.refresh_interval != previous.refresh_interval && saved.schedule.failures == 0 {
            saved.schedule.next_attempt = state::now() + settings.refresh_interval as f64;
        }
        if settings.automatic_updates && !previous.automatic_updates {
            saved.next_update_check = 0.0;
        }
        store.commit(saved)
    };
    if let Err(error) = saved_result {
        if previous.launch_at_login != settings.launch_at_login {
            let _ = platform::set_autostart(&app, previous.launch_at_login);
        }
        state.emit(&app);
        return Err(error);
    }
    {
        let mut store = state.store.lock().unwrap();
        store.snapshot.settings = settings.clone();
        if antigravity_source_changed {
            let mut restored = store.antigravity_readings.remove(&settings.antigravity_source).unwrap_or_default();
            restored.refreshing = store.snapshot.antigravity.refreshing;
            let previous_reading = std::mem::replace(&mut store.snapshot.antigravity, restored);
            if !previous_reading.groups.is_empty() {
                store.antigravity_readings.insert(previous.antigravity_source, state::AntigravitySnapshot {
                    groups: previous_reading.groups,
                    last_success: previous_reading.last_success,
                    ..Default::default()
                });
            }
            store.next_local_quota_read = 0.0;
        } else if settings.refresh_interval != previous.refresh_interval {
            store.next_local_quota_read = state::now() + settings.refresh_interval as f64;
        }
        if settings.antigravity_enabled != previous.antigravity_enabled {
            store.snapshot.antigravity.requires_action = false;
            if !settings.antigravity_enabled { store.snapshot.antigravity.refreshing = false; store.snapshot.antigravity_announcements.refreshing = false; }
        }
        if settings.monitoring_enabled != previous.monitoring_enabled {
            store.continuous = false;
        }
    }
    let active =
        settings.monitoring_enabled && !state.paused.load(Ordering::Relaxed) && !state.preview;
    if *state.active.borrow() != active {
        state.active.send_replace(active);
    }
    if !active {
        state.client.lock().await.stop().await;
    }
    let antigravity_active = settings.antigravity_enabled && !state.paused.load(Ordering::Relaxed) && !state.preview;
    if *state.antigravity_active.borrow() != antigravity_active || antigravity_source_changed { state.antigravity_active.send_replace(antigravity_active); }
    if !antigravity_active { state.antigravity_client.lock().await.stop().await; }
    if settings.antigravity_enabled && !previous.antigravity_enabled {
        let handle = app.clone();
        tauri::async_runtime::spawn(async move { tokio::join!(monitor::refresh_antigravity(&handle, true), monitor::refresh_antigravity_announcements(&handle)); });
    } else if antigravity_active && antigravity_source_changed {
        let handle = app.clone();
        tauri::async_runtime::spawn(async move { monitor::refresh_antigravity(&handle, true).await; });
    }
    if platform::visible_services(&state.store.lock().unwrap().snapshot) == (false, false) {
        platform::remove_popover(&app);
    }
    if !settings.automatic_updates {
        updates::cancel_check(&app);
    }
    state.emit(&app);
    if settings.language != previous.language || settings.cmd_q_closes_window != previous.cmd_q_closes_window {
        let language = state.store.lock().unwrap().snapshot.language();
        platform::set_application_menu(&app, language).map_err(|error| error.to_string())?;
    }
    if settings.monitoring_enabled && !previous.monitoring_enabled {
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            monitor::refresh_quota(&handle, true).await;
        });
    }
    Ok(get_snapshot(app))
}

#[tauri::command]
fn save_prices(
    app: AppHandle,
    prices: Vec<quota_core::ModelPricing>,
) -> Result<AppSnapshot, String> {
    if prices
        .iter()
        .any(|price| !["codex", "antigravity"].contains(&price.service.as_str()) || !price.is_valid())
    {
        return Err("模型价格无效，请检查名称、非负单价、倍率和上下文阈值。".into());
    }
    let state = controller(&app);
    {
        let mut store = state.store.lock().unwrap();
        let mut saved = store.saved.clone();
        for mut price in prices {
            price.model = price.model.trim().to_string();
            saved
                .overrides
                .insert(price.key(), price);
        }
        store.commit(saved)?;
        store.reprice();
    }
    state.emit(&app);
    Ok(get_snapshot(app))
}

#[tauri::command]
fn reset_price(app: AppHandle, service: String, model: String) -> Result<AppSnapshot, String> {
    if !["codex", "antigravity"].contains(&service.as_str()) { return Err("服务无效。".into()); }
    let state = controller(&app);
    {
        let mut store = state.store.lock().unwrap();
        let mut saved = store.saved.clone();
        saved
            .overrides
            .remove(&format!("{service}:{}", model.to_lowercase()));
        store.commit(saved)?;
        store.reprice();
    }
    state.emit(&app);
    Ok(get_snapshot(app))
}

#[tauri::command]
async fn update_prices(app: AppHandle) -> Result<AppSnapshot, String> {
    monitor::refresh_prices(&app, true).await?;
    Ok(get_snapshot(app))
}

#[tauri::command]
async fn clear_history(app: AppHandle, service: String) -> Result<AppSnapshot, String> {
    monitor::read_usage(&app, UsageRead::Clear(service)).await?;
    Ok(get_snapshot(app))
}

#[tauri::command]
async fn notification_permission() -> Result<platform::NotificationStatus, String> {
    platform::notification_permission(false).await
}
#[tauri::command]
async fn request_notification_permission() -> Result<platform::NotificationStatus, String> {
    platform::notification_permission(true).await
}
#[tauri::command]
fn mark_notification_guide_shown(app: AppHandle) -> Result<AppSnapshot, String> {
    let state = controller(&app);
    {
        let mut store = state.store.lock().unwrap();
        let mut saved = store.saved.clone();
        saved.preferences.insert(
            "notifications.persistentGuideShown".into(),
            serde_json::json!(true),
        );
        store.commit(saved)?;
        store.snapshot.notification_guide_shown = true;
    }
    state.emit(&app);
    Ok(get_snapshot(app))
}
#[tauri::command]
async fn test_notification(app: AppHandle) -> Result<(), String> {
    let state = controller(&app);
    let (settings, language) = {
        let store = state.store.lock().unwrap();
        (store.snapshot.settings.clone(), store.snapshot.language())
    };
    if !(settings.monitoring_enabled
        && (settings.recovery_notifications
            || settings.low_quota_notifications
            || settings.reset_credit_reminders
            || settings.quota_reset_reminders
            || settings.announcement_notifications)
        || settings.antigravity_enabled && settings.antigravity_announcement_notifications)
    {
        return Err("请先开启额度监测和至少一种通知。".into());
    }
    if !matches!(
        platform::notification_permission(false).await?.permission,
        platform::NotificationPermission::Granted | platform::NotificationPermission::System
    ) {
        return Err("通知未获允许，请在系统设置中开启。".into());
    }
    platform::send_notification(
        &app,
        language.text("Codex 通知测试", "Codex notification test"),
        language.text("通知已就绪，将按设置发送额度不足、恢复、重置前、重置卡到期或重置动态提醒。", "Notifications are ready. You'll receive the quota alerts and reset announcements you've enabled."),
        None,
    )
    .await
}
#[tauri::command]
fn open_notification_settings(app: AppHandle) -> Result<(), String> {
    platform::open_notification_settings(&app)
}
#[tauri::command]
fn open_external(app: AppHandle, url: String) -> Result<(), String> {
    platform::open_external(&app, &url)
}
#[tauri::command]
fn open_codex_thread(app: AppHandle, thread_id: String) -> Result<(), ()> {
    if !controller(&app).store.lock().unwrap().usage_details.local_codex_threads.contains(&thread_id) {
        return Err(());
    }
    app.opener()
        .open_url(format!("codex://threads/{thread_id}"), None::<&str>)
        .map_err(|_| ())
}
#[tauri::command]
async fn check_update(app: AppHandle) -> Result<AppSnapshot, String> {
    updates::check(&app).await
}
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<AppSnapshot, String> {
    updates::install(&app).await
}
#[tauri::command]
fn cancel_update(app: AppHandle) -> AppSnapshot {
    updates::cancel(&app)
}
#[tauri::command]
fn open_dashboard(app: AppHandle, page: Option<String>) {
    platform::open_window(&app);
    if let Some(page) = page {
        let _ = app.emit_to("main", "navigate", page);
    }
    platform::hide_popover_if_unpinned(&app);
}

#[tauri::command]
fn hide_popover(app: AppHandle) {
    platform::hide_popover(&app);
}

#[tauri::command]
fn set_popover_pinned(app: AppHandle, pinned: bool) {
    platform::set_popover_pinned(&app, pinned);
}

#[tauri::command]
fn set_popover_service(app: AppHandle, service: platform::PopoverService) {
    platform::set_popover_service(&app, service);
}

#[tauri::command]
fn get_popover_state(app: AppHandle) -> platform::PopoverState {
    platform::get_popover_state(&app)
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

pub fn run() {
    let context = tauri::generate_context!();
    #[cfg(any(target_os = "macos", windows))]
    let (context, import_error) = {
        let mut context = context;
        let error = upgrade::import_webview_settings(&context.config().identifier).err();
        if error.is_some() {
            // 导入失败时避免用默认偏好占用新目录，下次启动仍可重试。
            for window in &mut context.config_mut().app.windows {
                window.incognito = true;
            }
        }
        (context, error)
    };
    let window_state_directory = std::env::var_os("CODEX_QUOTA_DATA_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| dirs::data_dir().map(|path| path.join("CodexQuotaDock")))
        .expect("无法找到应用数据目录");
    let window_state_path = std::path::absolute(window_state_directory.join("window-state.json"))
        .expect("无法解析窗口状态保存路径");
    let window_state_flags = tauri_plugin_window_state::StateFlags::SIZE
        | tauri_plugin_window_state::StateFlags::POSITION
        | tauri_plugin_window_state::StateFlags::MAXIMIZED;
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            platform::open_window(app)
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_window_state::Builder::new()
            .with_filename(window_state_path.to_string_lossy())
            .with_state_flags(window_state_flags)
            .with_denylist(&[platform::POPOVER_LABEL])
            .build())
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_usage_details,
            get_usage_today,
            get_usage_tray,
            get_usage_models,
            popover_ready,
            usage_cost_detail,
            usage_cost_totals,
            usage_cost_buckets,
            usage_export::save_usage_csv,
            import_antigravity_folder,
            refresh_quota,
            refresh_codex,
            refresh_antigravity,
            scan_usage,
            save_settings,
            save_prices,
            reset_price,
            update_prices,
            clear_history,
            notification_permission,
            request_notification_permission,
            mark_notification_guide_shown,
            test_notification,
            open_notification_settings,
            open_external,
            open_codex_thread,
            check_update,
            install_update,
            cancel_update,
            updates::mark_release_notes_shown,
            open_dashboard,
            hide_popover,
            set_popover_pinned,
            set_popover_service,
            get_popover_state,
            quit_app
        ])
        .setup(move |app| {
            let state = Arc::new(Controller::new(app.handle()).map_err(std::io::Error::other)?);
            #[cfg(any(target_os = "macos", windows))]
            if let Some(error) = import_error {
                use tauri_plugin_dialog::DialogExt;
                let language = state.store.lock().unwrap().snapshot.language();
                app.dialog().message(quota_core::localized_format!(language,
                    "旧版界面偏好导入失败，本次筛选和表格设置仅临时生效。请退出旧版并检查数据目录权限后重试。\n{error}",
                    "Filter and table settings will only apply to this session. Quit the previous version and check data directory permissions, then try again.\n{error}"))
                    .title(language.text("无法导入界面偏好", "Could not import preferences")).show(|_| {});
            }
            // The plugin creates its default config directory, not a custom file's parent.
            if std::fs::create_dir_all(&window_state_directory).is_err() {
                state.store.lock().unwrap().snapshot.error
                    .get_or_insert_with(|| "无法创建窗口状态保存目录。".into());
            }
            {
                let mut store = state.store.lock().unwrap();
                #[cfg(target_os = "macos")]
                upgrade::restore_login_item(app.handle(), &mut store);
                store.snapshot.settings.launch_at_login = platform::autostart_enabled(app.handle());
            }
            app.manage(state.clone());
            platform::setup(app.handle())?;
            #[cfg(target_os = "macos")]
            notifications::setup(app.handle());
            #[cfg(not(target_os = "macos"))]
            {
                let handle = app.handle().clone();
                app.notification().on_action(move |action| {
                    if action.action_id() == "dismiss" {
                        return;
                    }
                    if let Some(url) = action
                        .notification()
                        .and_then(|v| v.extra().get("sourceUrl"))
                        .and_then(serde_json::Value::as_str)
                    {
                        let _ = platform::open_external(&handle, url);
                    } else {
                        platform::open_window(&handle);
                    }
                })?;
            }
            // 首次刷新菜单栏前先显示主窗口，避免 macOS 把启动时的隐藏状态当成关窗。
            platform::open_window(app.handle());
            state.emit(app.handle());
            monitor::start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Focused(true) = event {
                let app = window.app_handle();
                if let Some(state) = app.try_state::<Arc<Controller>>() {
                    state.refresh_system_language(app);
                }
            }
            if window.label() == platform::POPOVER_LABEL {
                match event {
                    tauri::WindowEvent::Focused(false) => {
                        platform::handle_popover_blur(window.app_handle());
                    }
                    tauri::WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        platform::hide_popover(window.app_handle());
                    }
                    _ => {}
                }
                return;
            }
            #[cfg(target_os = "macos")]
            if let tauri::WindowEvent::ThemeChanged(theme) = event {
                platform::update_app_icon(window.app_handle(), *theme);
            }
            #[cfg(windows)]
            if let tauri::WindowEvent::ThemeChanged(_) = event {
                platform::taskbar_theme::sync(window.app_handle());
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                #[cfg(windows)]
                {
                    let (codex, antigravity) = platform::visible_services(&controller(window.app_handle()).store.lock().unwrap().snapshot);
                    if !codex && !antigravity {
                        let _ = window.minimize();
                        return;
                    }
                }
                let _ = window.hide();
                let _ = window.emit_to("main", "window-visibility", false);
                #[cfg(target_os = "macos")]
                {
                    let app = window.app_handle();
                    let policy = platform::closed_window_policy(&controller(app).store.lock().unwrap().snapshot);
                    let _ = app.set_activation_policy(policy);
                }
            }
        })
        .build(context)
        .expect("无法启动 Codex Quota")
        .run(|app, event| match event {
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } => platform::open_window(app),
            tauri::RunEvent::Exit => {
                platform::power::cleanup();
                let state = controller(app);
                state.active.send_replace(false);
                state.antigravity_active.send_replace(false);
                updates::cancel_check(app);
                if let Some(task) = state.updates.lock().unwrap().downloading.take() {
                    task.abort();
                }
                tauri::async_runtime::block_on(async {
                    tokio::join!(async { state.client.lock().await.stop().await }, async { state.antigravity_client.lock().await.stop().await });
                });
            }
            _ => {}
        });
}
