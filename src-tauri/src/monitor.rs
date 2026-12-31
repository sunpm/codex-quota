use crate::{
    antigravity::FailureKind,
    client::CodexClient,
    session_titles::TitleReader,
    state::*,
};
use quota_core::{
    fingerprint, is_anthropic_model, localized_format, LocalUsageReader, ModelPricing, ResetAnnouncementFeed,
    OFFICIAL_PRICE_SOURCES,
};
use std::{
    collections::BTreeMap,
    path::{Component, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{watch, Mutex as AsyncMutex, Notify};

mod preview;

struct UsageReader {
    logs: LocalUsageReader,
    titles: TitleReader,
}

pub struct Controller {
    pub codex_home: std::path::PathBuf,
    pub store: Mutex<Store>,
    reader: Mutex<UsageReader>,
    pub usage_path: PathBuf,
    usage_writer: Mutex<Option<rusqlite::Connection>>,
    pub usage_read: [Mutex<Option<rusqlite::Connection>>; 2],
    scan_lock: AsyncMutex<()>,
    pub client: AsyncMutex<CodexClient>,
    pub antigravity_client: AsyncMutex<crate::antigravity::AntigravityClient>,
    pub http: reqwest::Client,
    pub active: watch::Sender<bool>,
    pub antigravity_active: watch::Sender<bool>,
    pub paused: AtomicBool,
    pub window_opened: Notify,
    pub usage_check: Notify,
    pub preview: bool,
    pub updates: Mutex<crate::updates::UpdateRuntime>,
}

pub fn controller(app: &AppHandle) -> Arc<Controller> {
    app.state::<Arc<Controller>>().inner().clone()
}

fn t3_home() -> Option<PathBuf> {
    let configured = std::env::var("T3CODE_HOME").unwrap_or_default();
    let path = match configured.trim() {
        "" => return dirs::home_dir().map(|home| home.join(".t3")),
        "~" => return dirs::home_dir(),
        value => match value.strip_prefix("~/").or_else(|| value.strip_prefix("~\\")) {
            Some(rest) => dirs::home_dir()?.join(rest.trim_start_matches(std::path::is_separator)),
            None => PathBuf::from(value),
        },
    };
    // T3 resolves dot segments lexically, including for directories that do not exist yet.
    let mut resolved = PathBuf::new();
    for part in std::path::absolute(path).ok()?.components() {
        if part == Component::ParentDir {
            resolved.pop();
        } else {
            resolved.push(part.as_os_str());
        }
    }
    Some(resolved)
}

impl Controller {
    pub fn new(app: &AppHandle) -> Result<Self, String> {
        let preview = std::env::var_os("CODEX_QUOTA_PREVIEW").is_some();
        let data_dir = std::env::var_os("CODEX_QUOTA_DATA_DIR");
        let isolated_preview = preview && data_dir.is_some();
        let data_dir = data_dir
            .map(std::path::PathBuf::from)
            .or_else(|| dirs::data_dir().map(|p| p.join("CodexQuotaDock")))
            .ok_or("无法找到应用数据目录")?;
        let codex_home = std::env::var_os("CODEX_HOME")
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from)
            .or_else(|| dirs::home_dir().map(|p| p.join(".codex")))
            .ok_or("无法找到 Codex 目录")?;
        let path = data_dir.join("desktop-state.json");
        let gemini_home = std::env::var_os("GEMINI_CLI_HOME")
            .filter(|value| !value.is_empty())
            .map(std::path::PathBuf::from)
            .or_else(|| dirs::home_dir().map(|home| home.join(".gemini")))
            .ok_or("无法找到 Antigravity 数据目录")?;
        let t3_home = t3_home();
        let mut usage_source = format!(
            "Codex: {}\nAntigravity: {}",
            codex_home.display(),
            gemini_home.display()
        );
        if let Some(home) = &t3_home {
            usage_source.push_str(&format!("\nT3 Code: {}", home.display()));
        }
        let (mut saved, error) = match SavedState::load(&path) {
            Ok(saved) => (saved, None),
            Err(error) => (SavedState::default(), Some(error)),
        };
        if isolated_preview {
            saved.preferences.entry("antigravity.cli.enabled".into()).or_insert(true.into());
        }
        let mut settings = Settings::from_preferences(&saved.preferences);
        if preview || error.is_some() {
            settings.automatic_updates = false;
        }
        if error.is_some() || (preview && !isolated_preview) {
            settings.monitoring_enabled = false;
            settings.antigravity_enabled = false;
        }
        if !settings.monitoring_enabled {
            saved.recovery.state = None;
            saved.low_quota.reset_baseline();
            saved.announcements.tracker.has_baseline = false;
        }
        if !settings.antigravity_enabled {
            saved.antigravity_announcements.tracker.has_baseline = false;
        } else if saved.antigravity_schedule.failures == 0 {
            // Quota snapshots are memory-only; a normal poll deadline must not delay startup.
            saved.antigravity_schedule.next_attempt = 0.0;
        }
        let snapshot = AppSnapshot {
            system_language: crate::platform::system_language(),
            antigravity: AntigravitySnapshot {
                retry: if settings.antigravity_source == AntigravitySource::Cli {
                    QuotaRetry::from_schedule(&saved.antigravity_schedule)
                } else { None },
                ..Default::default()
            },
            antigravity_announcements: AnnouncementSnapshot {
                events: saved.antigravity_announcements.feed.as_ref().map(|feed| feed.events.clone()).unwrap_or_default(),
                source_status: saved.antigravity_announcements.feed.as_ref().and_then(|feed| feed.source_status(now())),
                ..Default::default()
            },
            quota: QuotaSnapshot {
                history: saved.quota_history.series.clone(),
                retry: QuotaRetry::from_schedule(&saved.schedule),
                ..Default::default()
            },
            announcements: AnnouncementSnapshot {
                events: saved
                    .announcements
                    .feed
                    .as_ref()
                    .map(|v| v.events.clone())
                    .unwrap_or_default(),
                source_status: saved
                    .announcements
                    .feed
                    .as_ref()
                    .and_then(|v| v.source_status(now())),
                ..Default::default()
            },
            usage: UsageSnapshot {
                source: usage_source,
                ..Default::default()
            },
            prices: Vec::new(),
            price_date: String::new(),
            google_price_date: String::new(),
            updating_prices: false,
            price_update_error: None,
            version: app.package_info().version.to_string(),
            platform: std::env::consts::OS.into(),
            update: UpdateState::default(),
            installed_release_notes: crate::updates::installed_release_notes(app, &saved),
            notification_guide_shown: saved
                .preferences
                .get("notifications.persistentGuideShown")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
            error: error.clone(),
            settings: settings.clone(),
        };
        let mut store = Store {
            saved,
            snapshot,
            usage_details: Arc::default(),
            path,
            writable: error.is_none(),
            continuous: false,
            next_local_quota_read: 0.0,
            last_usage_read: 0.0,
            antigravity_readings: Default::default(),
        };
        if isolated_preview && error.is_none() {
            preview::populate(&mut store);
        }
        store.refresh_display_prices();
        let (active, _) = watch::channel(settings.monitoring_enabled && !preview);
        let (antigravity_active, _) = watch::channel(settings.antigravity_enabled && !preview);
        Ok(Self {
            codex_home: codex_home.clone(),
            scan_lock: AsyncMutex::new(()),
            store: Mutex::new(store),
            usage_path: data_dir.join("usage.sqlite3"),
            usage_writer: Mutex::new(None),
            usage_read: Default::default(),
            reader: Mutex::new(UsageReader {
                logs: LocalUsageReader::with_t3_home(codex_home, gemini_home, t3_home),
                titles: TitleReader::default(),
            }),
            client: AsyncMutex::new(CodexClient::default()),
            antigravity_client: AsyncMutex::new(crate::antigravity::AntigravityClient::default()),
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(25))
                .user_agent("CodexQuota")
                .build()
                .map_err(|_| "无法初始化网络客户端")?,
            active,
            antigravity_active,
            paused: AtomicBool::new(false),
            window_opened: Notify::new(),
            usage_check: Notify::new(),
            preview,
            updates: Mutex::new(Default::default()),
        })
    }

    pub fn emit(&self, app: &AppHandle) {
        let snapshot = self.store.lock().unwrap().snapshot.clone();
        crate::platform::update_tray(app, &snapshot);
        let _ = app.emit("app-state", snapshot);
    }

    pub fn refresh_system_language(&self, app: &AppHandle) {
        let system_language = crate::platform::system_language();
        let mut store = self.store.lock().unwrap();
        if store.snapshot.system_language == system_language {
            return;
        }
        let follows_system = store.snapshot.settings.language == LanguagePreference::System;
        store.snapshot.system_language = system_language;
        drop(store);
        if follows_system {
            let _ = crate::platform::set_application_menu(app, system_language);
        }
        self.emit(app);
    }

    pub fn set_paused(&self, app: &AppHandle, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
        let mut store = self.store.lock().unwrap();
        store.continuous = false;
        if !paused {
            store.saved.schedule.next_attempt = 0.0;
            store.saved.antigravity_schedule.next_attempt = 0.0;
            store.next_local_quota_read = 0.0;
        }
        self.active
            .send_replace(!paused && store.snapshot.settings.monitoring_enabled && !self.preview);
        self.antigravity_active.send_replace(!paused && store.snapshot.settings.antigravity_enabled && !self.preview);
        drop(store);
        if paused {
            crate::updates::cancel_check(app);
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let state = controller(&app);
                tokio::join!(async { state.client.lock().await.stop().await }, async { state.antigravity_client.lock().await.stop().await });
            });
        } else {
            self.usage_check.notify_one();
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::join!(refresh_quota(&app, true), refresh_antigravity(&app, false), refresh_announcements(&app), refresh_antigravity_announcements(&app));
            });
        }
    }
}

pub async fn notify(app: &AppHandle, title: &str, body: &str, source_url: Option<&str>) {
    let result = match crate::platform::notification_permission(false).await {
        Ok(status)
            if matches!(
                status.permission,
                crate::platform::NotificationPermission::Granted
                    | crate::platform::NotificationPermission::System
            ) =>
        {
            crate::platform::send_notification(app, title, body, source_url).await
        }
        Ok(_) => return,
        Err(error) => Err(error),
    };
    if let Err(error) = result {
        controller(app).store.lock().unwrap().snapshot.error = Some(error);
    }
}

pub async fn refresh_quota(app: &AppHandle, force: bool) {
    let state = controller(app);
    let mut activity = state.active.subscribe();
    {
        let mut store = state.store.lock().unwrap();
        if !*activity.borrow()
            || store.snapshot.quota.refreshing
            || !store.saved.schedule.can_refresh(force, now())
        {
            return;
        }
        store.snapshot.quota.refreshing = true;
    }
    let mut client = state.client.lock().await;
    let result = tokio::select! {
        result = client.sample() => Some(result),
        _ = activity.changed() => { client.stop().await; None },
    };
    drop(client);
    let time = now();
    let gap = if let Some(Ok(sample)) = &result {
        let store = state.store.lock().unwrap();
        store.saved.quota_history.gap(
            &sample.fingerprint,
            &sample.windows,
            time,
            store.continuous,
            store.snapshot.settings.refresh_interval as f64 * 3.0,
        )
    } else {
        None
    };
    let logs = if let Some(gap) = gap {
        let home = state.codex_home.clone();
        tauri::async_runtime::spawn_blocking(move || gap.read(&home)).await.unwrap_or_default()
    } else {
        Default::default()
    };
    let mut messages: Vec<(String, String)> = Vec::new();
    {
        let mut store = state.store.lock().unwrap();
        store.snapshot.quota.refreshing = false;
        if !*activity.borrow() {
            return;
        }
        match result {
            Some(Ok(mut sample)) => {
                let settings = store.snapshot.settings.clone();
                let language = store.snapshot.language();
                let continuous = store.continuous;
                store.continuous = store.saved.quota_history.reconcile_and_observe(
                    &sample.fingerprint,
                    &mut sample.windows,
                    time,
                    continuous,
                    settings.refresh_interval as f64 * 3.0,
                    quota_core::QuotaEvidence { reset_credits: sample.reset_credits.as_ref(), logs },
                );
                let tracked = store.saved.quota_history.tracking_windows(&sample.windows);
                let recovered = store
                    .saved
                    .recovery
                    .observe(&sample.fingerprint, &tracked, time);
                if settings.recovery_notifications && !recovered.is_empty() {
                    let labels = recovered
                        .iter()
                        .map(|window| window.display_label(language))
                        .collect::<Vec<_>>()
                        .join(language.text("、", ", "));
                    messages.push((
                        language.text("Codex 额度已恢复至 100%", "Codex quota restored to 100%").into(),
                        localized_format!(language, "{labels}已恢复，可以继续使用。", "You can use your quota again: {labels}."),
                    ));
                }
                let low_windows = store.saved.low_quota.observe(
                    &sample.fingerprint,
                    &tracked,
                    settings.low_quota_thresholds,
                    time,
                );
                if settings.low_quota_notifications && !low_windows.is_empty() {
                    let details = low_windows
                        .iter()
                        .map(|window| {
                            let remaining = window.remaining();
                            let percent = if remaining > 0.0 && remaining < 0.1 {
                                language.text("不足 0.1", "<0.1").into()
                            } else {
                                format!("{remaining:.1}")
                            };
                            localized_format!(language, "{} · {}剩余 {percent}%。", "{} · {}: {percent}% remaining.", window.name, window.display_label(language))
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    messages.push((language.text("Codex 额度不足", "Codex quota is low").into(), details));
                }
                store
                    .saved
                    .reminded_credits
                    .retain(|_, expiration| *expiration > time);
                store.saved.deadline_reminders.prune(time);
                let mut expirations = Vec::new();
                if let Some(credits) = &sample.reset_credits {
                    for credit in credits.available_credits() {
                        if let Some(expiration) = credit.expires_at.filter(|v| *v > time) {
                            let key = fingerprint(&format!("{}:{}", sample.fingerprint, credit.id));
                            let previously_reminded =
                                store.saved.reminded_credits.remove(&key).is_some();
                            let due = store.saved.deadline_reminders.observe(
                                format!("credit:{key}"),
                                expiration,
                                expiration,
                                time,
                                &settings.reset_credit_reminder_minutes,
                            );
                            if due.is_some() && !previously_reminded {
                                expirations.push(expiration);
                            }
                        }
                    }
                }
                if settings.reset_credit_reminders && !expirations.is_empty() {
                    let earliest = expirations.iter().copied().fold(f64::INFINITY, f64::min);
                    let when = chrono::DateTime::from_timestamp(earliest as i64, 0)
                        .map(|d| {
                            d.with_timezone(&chrono::Local)
                                .format(language.text("%m-%d %H:%M", "%b %-d %H:%M"))
                                .to_string()
                        })
                        .unwrap_or_default();
                    messages.push((
                        language.text("Codex 重置卡即将到期", "Codex reset credits expire soon").into(),
                        localized_format!(language,
                            "{} 张重置卡即将到期，最早于 {when} 到期。",
                            "Expiring reset credits: {}. Earliest expiry: {when}.",
                            expirations.len()
                        ),
                    ));
                }
                let mut upcoming_resets = Vec::new();
                for (window, cycle) in sample.windows.iter().zip(&tracked) {
                    let Some(deadline) = window.resets_at.filter(|deadline| *deadline > time)
                    else {
                        continue;
                    };
                    // A lead time spanning an entire quota window is not a pre-reset warning.
                    let minutes: Vec<_> = settings
                        .quota_reset_reminder_minutes
                        .iter()
                        .copied()
                        .filter(|minutes| {
                            window
                                .duration_minutes
                                .is_none_or(|duration| i64::from(*minutes) < duration)
                        })
                        .collect();
                    let key = fingerprint(&format!("{}:{}", sample.fingerprint, window.id));
                    let due = store.saved.deadline_reminders.observe(
                        format!("quota:{key}"),
                        deadline,
                        cycle.resets_at.unwrap_or(deadline),
                        time,
                        &minutes,
                    );
                    if due.is_some() && window.remaining() > 0.0 {
                        let remaining = if window.remaining() < 0.1 {
                            language.text("不足 0.1", "<0.1").into()
                        } else {
                            format!("{:.1}", window.remaining())
                        };
                        let when = chrono::DateTime::from_timestamp(deadline as i64, 0)
                            .map(|date| {
                                date.with_timezone(&chrono::Local)
                                    .format(language.text("%m-%d %H:%M", "%b %-d %H:%M"))
                                    .to_string()
                            })
                            .unwrap_or_default();
                        upcoming_resets.push(localized_format!(language,
                            "{}还剩 {remaining}%，将于 {when} 重置。",
                            "{}: {remaining}% remaining. Resets {when}.",
                            window.display_label(language)
                        ));
                    }
                }
                if settings.quota_reset_reminders && !upcoming_resets.is_empty() {
                    messages.push((
                        language.text("Codex 额度即将重置", "Codex quota resets soon").into(),
                        localized_format!(language, "{}\n可在重置前使用剩余额度。", "{}\nYou can use the remaining quota before it resets.", upcoming_resets.join("\n")),
                    ));
                }
                store.saved.schedule.succeeded();
                store.saved.schedule.next_attempt = time + settings.refresh_interval as f64;
                store.snapshot.quota = QuotaSnapshot {
                    plan_type: sample.plan_type,
                    windows: sample.windows,
                    credits: sample.credits,
                    individual_limit: sample.individual_limit,
                    reset_credits: sample.reset_credits,
                    history: store.saved.quota_history.series.clone(),
                    error: None,
                    retry: None,
                    last_success: store.saved.quota_history.last_observation,
                    refreshing: false,
                };
            }
            Some(Err(error)) => {
                store.continuous = false;
                store.saved.schedule.failed(error.retry_after, now());
                store.snapshot.quota.error = Some(error.message);
                store.snapshot.quota.retry = QuotaRetry::from_schedule(&store.saved.schedule);
            }
            None => {
                store.continuous = false;
            }
        }
        // Persist the observed baseline before notifying, including while reminders are disabled.
        if store.persist().is_err() {
            messages.clear();
        }
    }
    for (title, body) in messages {
        notify(app, &title, &body, None).await;
    }
    state.emit(app);
}

fn retain_antigravity_group(group: &mut quota_core::AntigravityGroup) -> bool {
    let includes_gpt = |name: &str| {
        name.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|part| part.eq_ignore_ascii_case("gpt"))
    };
    // Antigravity reports Claude and GPT as one shared group with its own windows.
    if is_anthropic_model(&group.name) {
        return includes_gpt(&group.name);
    }
    group.buckets.retain(|bucket| {
        let labels = [bucket.name.as_str(), bucket.id.as_str()];
        !labels.into_iter().any(is_anthropic_model) || labels.into_iter().any(includes_gpt)
    });
    !group.buckets.is_empty()
}

pub async fn refresh_antigravity(app: &AppHandle, force: bool) {
    let state = controller(app);
    let mut activity = state.antigravity_active.subscribe();
    let source = {
        let mut store = state.store.lock().unwrap();
        if !*activity.borrow()
            || store.snapshot.antigravity.refreshing
            || !store.can_refresh_antigravity(force)
        {
            return;
        }
        store.snapshot.antigravity.refreshing = true;
        store.snapshot.settings.antigravity_source
    };
    state.emit(app);
    let mut client = state.antigravity_client.lock().await;
    let result = tokio::select! {
        result = client.sample(source) => Some(result),
        _ = activity.changed() => { client.stop().await; None },
    };
    drop(client);
    {
        let mut store = state.store.lock().unwrap();
        store.snapshot.antigravity.refreshing = false;
        if *activity.borrow() && source == store.snapshot.settings.antigravity_source {
            let read_at = now();
            let next = read_at + store.snapshot.settings.refresh_interval as f64;
            match result {
                Some(Ok(Some(mut groups))) => {
                    groups.retain_mut(retain_antigravity_group);
                    let last_success = match source {
                        AntigravitySource::Cli => {
                            store.saved.antigravity_schedule.succeeded();
                            store.saved.antigravity_schedule.next_attempt = next;
                            Some(read_at)
                        }
                        AntigravitySource::Ide => {
                            store.next_local_quota_read = next;
                            let prior = &store.snapshot.antigravity;
                            // The IDE row has no source timestamp. Only timestamp observed changes.
                            if !prior.groups.is_empty() && prior.groups != groups {
                                Some(read_at)
                            } else {
                                prior.last_success
                            }
                        }
                        AntigravitySource::Desktop => {
                            store.next_local_quota_read = next;
                            Some(read_at)
                        }
                    };
                    store.snapshot.antigravity = AntigravitySnapshot {
                        groups,
                        last_success,
                        ..Default::default()
                    };
                }
                Some(Ok(None)) => {
                    store.next_local_quota_read = next;
                    store.snapshot.antigravity.retry = None;
                    store.snapshot.antigravity.error = store.snapshot.antigravity.groups.is_empty()
                        .then(|| "请在 Antigravity 桌面 App 中打开「设置 → 模型」。".into());
                }
                Some(Err(error)) if source != AntigravitySource::Cli => {
                    store.next_local_quota_read = next;
                    store.snapshot.antigravity.retry = None;
                    store.snapshot.antigravity.error = Some(error.message);
                }
                Some(Err(error)) => {
                    store.saved.antigravity_schedule.failed(error.retry_after, now());
                    let retry = QuotaRetry::from_schedule(&store.saved.antigravity_schedule);
                    let snapshot = &mut store.snapshot.antigravity;
                    // agy can ask for sign-in transiently even with a working session.
                    let confirm_login = error.kind == FailureKind::Login
                        && snapshot.last_success.is_some()
                        && !snapshot.login_reported;
                    snapshot.login_reported = error.kind == FailureKind::Login;
                    snapshot.requires_action = error.kind != FailureKind::Transient && !confirm_login;
                    snapshot.error = Some(if confirm_login {
                        "Antigravity CLI 未能返回额度。".into()
                    } else {
                        error.message
                    });
                    snapshot.retry = if snapshot.requires_action { None } else { retry };
                }
                None => {}
            }
            if source == AntigravitySource::Cli {
                let _ = store.persist();
            }
        }
    }
    state.emit(app);
}

pub enum UsageRead {
    Incremental,
    Rescan(Option<String>),
    Import(PathBuf),
    Clear(String),
}

pub async fn read_usage(
    app: &AppHandle,
    request: UsageRead,
) -> Result<Option<quota_core::AntigravityImportResult>, String> {
    let state = controller(app);
    let busy = "当前无法导入，请在用量扫描结束后重试。";
    if state.preview {
        return if matches!(request, UsageRead::Import(_)) { Err(busy.into()) } else { Ok(None) };
    }
    let _scan = match request {
        UsageRead::Incremental => match state.scan_lock.try_lock() {
            Ok(guard) => guard,
            Err(_) => return Ok(None),
        },
        UsageRead::Import(_) => state.scan_lock.try_lock().map_err(|_| busy)?,
        UsageRead::Rescan(_) | UsageRead::Clear(_) => state.scan_lock.lock().await,
    };
    state.store.lock().unwrap().snapshot.usage.refreshing = true;
    state.emit(app);
    let worker = state.clone();
    let app_handle = app.clone();
    let scan = tauri::async_runtime::spawn_blocking(move || scan_usage(&worker, &app_handle, request)).await;
    let result = scan.unwrap_or_else(|_| Err("用量扫描未完成，请重新扫描。".into()));
    {
        let mut store = state.store.lock().unwrap();
        store.snapshot.usage.refreshing = false;
        store.last_usage_read = now();
        if let Err(error) = &result {
            store.snapshot.usage.warnings = vec![error.clone()];
        }
    }
    state.emit(app);
    #[cfg(target_os = "macos")]
    state.usage_check.notify_one();
    result
}

fn scan_usage(state: &Controller, app: &AppHandle, request: UsageRead) -> Result<Option<quota_core::AntigravityImportResult>, String> {
    let prices = state.store.lock().unwrap().saved.prices();
    let mut writer = state.usage_writer.lock().unwrap();
    let mut reader = state.reader.lock().unwrap();
    let UsageReader { logs, titles } = &mut *reader;
    let db = match writer.as_mut() {
        Some(db) => db,
        None => {
            let db = quota_core::open_usage_db(&state.usage_path, &prices)?;
            // 升级后第一次扫描可能需要重读全部源文件，先让已保存的历史可查。
            if db.query_row("SELECT EXISTS(SELECT 1 FROM usage_records)", [], |r| r.get::<_, bool>(0))
                .map_err(|e| e.to_string())?
            {
                let project_roots = db.prepare("SELECT project, root FROM project_roots")
                    .and_then(|mut stmt| stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
                    .map_err(|e| e.to_string())?;
                publish_usage(state, &db, titles, quota_core::UsageScan { project_roots, ..Default::default() })
                    .map_err(|e| e.to_string())?;
                state.emit(app);
            }
            writer.insert(db)
        }
    };
    let rescan = matches!(request, UsageRead::Rescan(None));
    let imported = match request {
        UsageRead::Import(root) => Some(logs.import_antigravity(db, &prices, &root)?),
        UsageRead::Rescan(Some(service)) => { logs.invalidate_service(db, &service)?; None }
        UsageRead::Clear(service) => { logs.clear_history(db, &service)?; None }
        _ => None,
    };
    let scan = logs.scan(db, &prices, rescan)?;
    publish_usage(state, db, titles, scan).map_err(|e| e.to_string())?;
    Ok(imported)
}

fn publish_usage(
    state: &Controller,
    db: &rusqlite::Connection,
    titles: &mut TitleReader,
    mut scan: quota_core::UsageScan,
) -> rusqlite::Result<()> {
    let previous = {
        let store = state.store.lock().unwrap();
        let usage = &store.snapshot.usage;
        (!scan.changed && usage.scanned_at.is_some()).then(|| {
            (usage.record_count, usage.first_record_at, store.usage_details.models.clone())
        })
    };
    let records_changed = previous.is_none();
    let (count, first, models) = if let Some(stats) = previous {
        stats
    } else {
        let (count, first) = db.query_row(
            "SELECT (SELECT count(*) FROM usage_records), (SELECT min(date) FROM usage_records)",
            [], |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let models = db.prepare("SELECT DISTINCT service, model FROM usage_records ORDER BY service, model")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        (count, first, models)
    };
    let session_titles = titles.read(&state.codex_home, db, records_changed, &mut scan.warnings)?;
    let mut store = state.store.lock().unwrap();
    let details = UsageDetails {
        models,
        project_roots: scan.project_roots,
        session_titles: session_titles.map(Arc::new).unwrap_or_else(|| store.usage_details.session_titles.clone()),
        codex_thread_parents: scan.codex_thread_parents,
        local_codex_threads: scan.local_codex_threads,
    };
    if records_changed || *store.usage_details != details {
        let models_changed = store.usage_details.models != details.models;
        store.usage_details = Arc::new(details);
        store.snapshot.usage.record_count = count;
        store.snapshot.usage.first_record_at = first;
        store.snapshot.usage.revision += 1;
        if models_changed {
            store.snapshot.usage.services = store.usage_details.models.iter().map(|(service, _)| service.clone()).collect();
            store.refresh_display_prices();
        }
    }
    store.snapshot.usage.warnings = scan.warnings;
    store.snapshot.usage.file_count = scan.file_count;
    store.snapshot.usage.scanned_at = Some(now());
    Ok(())
}

fn retry_after(response: &reqwest::Response) -> Option<f64> {
    if !matches!(response.status().as_u16(), 429 | 503) {
        return None;
    }
    let value = response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    let seconds = value.parse::<f64>().ok().or_else(|| {
        chrono::DateTime::parse_from_rfc2822(value)
            .ok()
            .map(|date| date.timestamp() as f64 - now())
    });
    Some(
        seconds
            .filter(|value| value.is_finite())
            .unwrap_or(600.0)
            .max(600.0),
    )
}

async fn download_prices(
    http: &reqwest::Client,
    provider: &str,
    url: &str,
    date: chrono::NaiveDate,
) -> Result<BTreeMap<String, ModelPricing>, (String, Option<f64>)> {
    let response = http
        .get(url)
        .header(reqwest::header::ACCEPT, "text/markdown")
        .send()
        .await
        .map_err(|_| (format!("无法下载 {provider} 官方价格，请检查网络。"), None))?;
    if !response.status().is_success() {
        return Err((
            format!("{provider} 官方价格暂不可用（HTTP {}）。", response.status().as_u16()),
            retry_after(&response),
        ));
    }
    let text = response
        .text()
        .await
        .map_err(|_| (format!("{provider} 官方价格下载未完成。"), None))?;
    quota_core::decode_official_prices(provider, &text, date).map_err(|error| (error, None))
}

pub async fn change_prices(
    app: &AppHandle,
    update: impl FnOnce(&mut SavedState) + Send + 'static,
) -> Result<(), String> {
    let state = controller(app);
    let _scan = state.scan_lock.lock().await;
    let worker = state.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        let mut proposed = worker.store.lock().unwrap().saved.clone();
        update(&mut proposed);
        let prices = proposed.prices();
        let mut writer = worker.usage_writer.lock().unwrap();
        let tx = writer.as_mut().map(rusqlite::Connection::transaction).transpose()
            .map_err(|e| e.to_string())?;
        if let Some(tx) = &tx {
            quota_core::reprice(tx, &prices).map_err(|e| e.to_string())?;
        }
        // 重新计价期间其他设置和额度可能已更新，只合入价格相关字段。
        let previous = {
            let mut store = worker.store.lock().unwrap();
            let previous = store.saved.clone();
            let mut saved = previous.clone();
            saved.catalog = proposed.catalog;
            saved.price_refreshes = proposed.price_refreshes;
            saved.official_pricing = proposed.official_pricing;
            saved.overrides = proposed.overrides;
            store.commit(saved)?;
            previous
        };
        if let Some(tx) = tx {
            if let Err(error) = tx.commit() {
                let mut store = worker.store.lock().unwrap();
                store.saved.catalog = previous.catalog;
                store.saved.price_refreshes = previous.price_refreshes;
                store.saved.official_pricing = previous.official_pricing;
                store.saved.overrides = previous.overrides;
                store.persist()?;
                return Err(error.to_string());
            }
        }
        let mut store = worker.store.lock().unwrap();
        store.refresh_display_prices();
        store.snapshot.usage.revision += 1;
        Ok(())
    }).await.map_err(|e| e.to_string())??;
    state.emit(app);
    #[cfg(target_os = "macos")]
    state.usage_check.notify_one();
    Ok(())
}

pub async fn refresh_prices(app: &AppHandle, manual: bool) -> Result<(), String> {
    let state = controller(app);
    let mut errors = Vec::new();
    let sources = {
        let mut store = state.store.lock().unwrap();
        if state.preview {
            return Err("离线预览不下载官方价格。".into());
        }
        if !manual && !store.snapshot.settings.automatic_updates {
            return Ok(());
        }
        if store.snapshot.updating_prices {
            return Err("官方价格正在更新。".into());
        }
        let time = now();
        let mut sources = Vec::new();
        for (provider, url) in OFFICIAL_PRICE_SOURCES {
            if store.saved.can_refresh_prices(provider, manual, time) {
                sources.push((provider, url));
            } else if manual {
                errors.push(format!("{provider} 官方价格仍在冷却时间内，请稍后重试。"));
            }
        }
        if sources.is_empty() {
            return if manual {
                Err("官方价格仍在冷却时间内，请稍后重试。".into())
            } else {
                Ok(())
            };
        }
        store.snapshot.updating_prices = true;
        store.snapshot.price_update_error = None;
        sources
    };
    state.emit(app);
    let date = chrono::Utc::now().date_naive();
    let mut catalog = BTreeMap::new();
    let mut updated = Vec::new();
    for (provider, url) in sources {
        match download_prices(&state.http, provider, url, date).await {
            Ok(prices) => {
                catalog.extend(prices);
                updated.push(provider);
            }
            Err((error, retry)) => {
                errors.push(error);
                let mut store = state.store.lock().unwrap();
                store.saved.price_refresh_failed(provider, retry);
                let _ = store.persist();
            }
        }
    }

    // Commit successful sources together so usage is repriced only once.
    let result = if updated.is_empty() {
        Err(errors.join("\n"))
    } else {
        let providers = updated.clone();
        let result = change_prices(app, move |saved| {
            if !saved.official_pricing {
                saved.catalog.clear();
                saved.official_pricing = true;
            }
            saved.catalog.extend(catalog);
            for provider in providers {
                let source = saved.price_refreshes.entry(provider.into()).or_default();
                source.date = date.to_string();
                source.schedule.succeeded();
                source.schedule.next_attempt = now() + 86_400.0;
            }
        }).await;
        if result.is_err() {
            let mut store = state.store.lock().unwrap();
            for provider in updated {
                store.saved.price_refresh_failed(provider, None);
            }
            let _ = store.persist();
        }
        result
    };
    {
        let mut store = state.store.lock().unwrap();
        store.snapshot.updating_prices = false;
        store.snapshot.price_update_error = result.as_ref().err().cloned()
            .or_else(|| (!errors.is_empty()).then(|| errors.join("\n")));
    }
    state.emit(app);
    result
}

pub async fn refresh_announcements(app: &AppHandle) {
    refresh_announcement_feed(app, false).await;
}

pub async fn refresh_antigravity_announcements(app: &AppHandle) {
    refresh_announcement_feed(app, true).await;
}

async fn refresh_announcement_feed(app: &AppHandle, antigravity: bool) {
    let state = controller(app);
    let mut activity = if antigravity { state.antigravity_active.subscribe() } else { state.active.subscribe() };
    let etag = {
        let mut store = state.store.lock().unwrap();
        let Store { saved, snapshot, .. } = &mut *store;
        let (saved, snapshot) = if antigravity {
            (&mut saved.antigravity_announcements, &mut snapshot.antigravity_announcements)
        } else {
            (&mut saved.announcements, &mut snapshot.announcements)
        };
        if !*activity.borrow() || snapshot.refreshing || now() < saved.next_request { return; }
        snapshot.refreshing = true;
        saved.next_request = now() + 600.0;
        let etag = saved.feed.as_ref().and(saved.etag.clone());
        let _ = store.persist();
        etag
    };
    state.emit(app);
    let request = async {
        let mut request = state
            .http
            .get(if antigravity { "https://aihot.news/api/v1/antigravity-resets/recent" } else { "https://aihot.news/api/v1/codex-resets/recent" })
            .header("Accept", "application/json");
        if let Some(etag) = etag {
            request = request.header("If-None-Match", etag);
        }
        let response = request
            .send()
            .await
            .map_err(|_| ("无法读取 AIHOT 动态，请检查网络。".to_string(), None))?;
        let status = response.status();
        if status.as_u16() == 304 {
            return Ok(None);
        }
        if !status.is_success() {
            let retry = retry_after(&response);
            return Err((
                format!("AIHOT 请求失败（HTTP {}），稍后自动重试。", status.as_u16()),
                retry,
            ));
        }
        let etag = response
            .headers()
            .get("ETag")
            .and_then(|v| v.to_str().ok())
            .map(String::from);
        let bytes = response
            .bytes()
            .await
            .map_err(|_| ("无法读取 AIHOT 动态。".to_string(), None))?;
        let feed = if antigravity { ResetAnnouncementFeed::decode_antigravity(&bytes) } else { ResetAnnouncementFeed::decode(&bytes) }.map_err(|error| (error, None))?;
        Ok(Some((feed, etag)))
    };
    let response = tokio::select! { result=request => Some(result), _=activity.changed() => None };
    let mut notifications = Vec::new();
    {
        let mut store = state.store.lock().unwrap();
        let Store { saved, snapshot, .. } = &mut *store;
        let enabled = if antigravity { snapshot.settings.antigravity_announcement_notifications } else { snapshot.settings.announcement_notifications };
        let (saved, snapshot) = if antigravity {
            (&mut saved.antigravity_announcements, &mut snapshot.antigravity_announcements)
        } else {
            (&mut saved.announcements, &mut snapshot.announcements)
        };
        snapshot.refreshing = false;
        if !*activity.borrow() { return; }
        match response {
            Some(Ok(updated)) => {
                if let Some((feed, etag)) = updated {
                    saved.feed = Some(feed);
                    saved.etag = etag;
                }
                if let Some(feed) = &saved.feed {
                    notifications = saved.tracker.observe(&feed.events, enabled, now());
                    snapshot.events = feed.events.clone();
                    snapshot.source_status = feed.source_status(now());
                    snapshot.error = None;
                    snapshot.last_success = Some(now());
                } else {
                    snapshot.error = Some("AIHOT 未返回首次快照。".into());
                }
            }
            Some(Err((error, retry))) => {
                if let Some(retry) = retry { saved.next_request = now() + retry; }
                snapshot.error = Some(error);
                snapshot.source_status = saved.feed.as_ref().and_then(|feed| feed.source_status(now()));
            }
            None => {}
        }
        if store.persist().is_err() {
            notifications.clear();
        }
    }
    for event in notifications {
        if let Some(post) = event.latest_post() {
            let language = state.store.lock().unwrap().snapshot.language();
            notify(
                app,
                &event.notification_title(language, antigravity),
                &post.text,
                Some(&post.url),
            )
            .await;
        }
    }
    state.emit(app);
}

fn scan_usage_if_due(app: &AppHandle, state: &Controller, main_visible: bool) {
    let visible = main_visible || app.get_webview_window(crate::platform::POPOVER_LABEL)
        .is_some_and(|window| window.is_visible().unwrap_or(false));
    let interval = if visible { 30.0 } else { 300.0 };
    let store = state.store.lock().unwrap();
    if store.snapshot.usage.refreshing || now() < store.last_usage_read + interval {
        return;
    }
    drop(store);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = read_usage(&app, UsageRead::Incremental).await;
    });
}

#[cfg(target_os = "macos")]
async fn refresh_tray_today(app: &AppHandle, state: &Controller) {
    let (start, now, revision) = {
        let store = state.store.lock().unwrap();
        let snapshot = &store.snapshot;
        let usage = &snapshot.usage;
        if snapshot.settings.tray_today_metrics.is_empty() || usage.scanned_at.is_none() {
            return;
        }
        let now = chrono::Local::now();
        let Some(midnight) = now.date_naive().and_time(chrono::NaiveTime::MIN)
            .and_local_timezone(chrono::Local).earliest() else { return };
        let start = midnight.timestamp();
        if usage.tray_today.as_ref().is_some_and(|t| t.start == start && t.revision == usage.revision) {
            return;
        }
        (start, now.timestamp_millis() as f64 / 1000.0, usage.revision)
    };
    let today = crate::get_usage_today(app.clone(), "all".into(), start as f64, now).await;
    let snapshot = {
        let mut store = state.store.lock().unwrap();
        store.snapshot.usage.tray_today = today.ok().map(|summary| summary.tray_today(start, revision));
        store.snapshot.clone()
    };
    crate::platform::update_tray(app, &snapshot);
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = controller(&app);
        if state.preview {
            return;
        }
        let mut interval = tokio::time::interval(Duration::from_secs(5));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut was_visible = false;
        loop {
            let (explicitly_opened, usage_only) = tokio::select! {
                biased;
                _ = state.window_opened.notified() => {
                    interval.reset();
                    (true, false)
                }
                _ = interval.tick() => (false, false),
                _ = state.usage_check.notified() => (false, true),
            };
            if state.paused.load(Ordering::Relaxed) {
                continue;
            }
            let visible = app.get_webview_window("main").is_some_and(|w| {
                w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false)
            });
            scan_usage_if_due(&app, &state, visible);
            #[cfg(target_os = "macos")]
            refresh_tray_today(&app, &state).await;
            if usage_only {
                continue;
            }
            // 从系统任务栏还原窗口时不会经过 open_window。
            let opened = explicitly_opened || (visible && !was_visible);
            was_visible = visible;
            let (quota, announcements, antigravity, antigravity_announcements, prices, update) = {
                let store = state.store.lock().unwrap();
                (
                    store.snapshot.settings.monitoring_enabled
                        && store.saved.schedule.can_refresh(false, now()),
                    store.snapshot.settings.monitoring_enabled
                        && now() >= store.saved.announcements.next_request,
                    store.snapshot.settings.antigravity_enabled
                        && store.can_refresh_antigravity(false),
                    store.snapshot.settings.antigravity_enabled
                        && now() >= store.saved.antigravity_announcements.next_request,
                    store.snapshot.settings.automatic_updates
                        && !store.snapshot.updating_prices
                        && OFFICIAL_PRICE_SOURCES.iter()
                            .any(|(provider, _)| store.saved.can_refresh_prices(provider, false, now())),
                    store.snapshot.settings.automatic_updates
                        && (now() >= store.saved.next_update_check
                            || (opened && !matches!(
                                store.snapshot.update.status.as_str(),
                                "available" | "installError"
                            ))),
                )
            };
            if quota {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    refresh_quota(&app, false).await;
                });
            }
            if announcements {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    refresh_announcements(&app).await;
                });
            }
            if antigravity {
                let app = app.clone();
                tauri::async_runtime::spawn(async move { refresh_antigravity(&app, false).await; });
            }
            if antigravity_announcements {
                let app = app.clone();
                tauri::async_runtime::spawn(async move { refresh_antigravity_announcements(&app).await; });
            }
            if prices {
                let app = app.clone();
                tauri::async_runtime::spawn(async move { let _ = refresh_prices(&app, false).await; });
            }
            if update {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = crate::updates::check(&app).await;
                });
            }
        }
    });
}
