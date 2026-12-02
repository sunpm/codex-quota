use crate::{
    monitor::{controller, read_usage, UsageRead},
    state::{now, AppSnapshot, Store, UsageSyncSchedule, UsageSyncSnapshot, UsageSyncStatus},
    usage_cloud::{self, CachedRows, CloudFolder},
};
use chrono::{DateTime, Local, NaiveDate, NaiveTime};
use quota_core::usage_sync::{aggregate_months, MinuteUsage};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::atomic::Ordering};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

type Months = BTreeMap<String, Vec<MinuteUsage>>;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    folder: Option<CloudFolder>,
    schedule: UsageSyncSchedule,
    daily_time: NaiveTime,
    next_daily_date: Option<NaiveDate>,
    last_attempt: Option<f64>,
    last_success: Option<f64>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            folder: None,
            schedule: UsageSyncSchedule::default(),
            daily_time: NaiveTime::from_hms_opt(12, 0, 0).unwrap(),
            next_daily_date: None,
            last_attempt: None,
            last_success: None,
        }
    }
}

impl Preferences {
    fn snapshot(&self, version: u64) -> UsageSyncSnapshot {
        UsageSyncSnapshot {
            enabled: self.folder.is_some(),
            folder_name: self.folder.as_ref().map(|folder| folder.name.clone()),
            schedule: self.schedule,
            daily_time: self.daily_time.format("%H:%M").to_string(),
            last_success_at: self.last_success,
            version,
            ..Default::default()
        }
    }

    fn due(&self, at: DateTime<Local>) -> bool {
        if self.folder.is_none() {
            return false;
        }
        let Some(last) = self.last_attempt else {
            return true;
        };
        let minutes = match self.schedule {
            UsageSyncSchedule::Manual => return false,
            UsageSyncSchedule::Daily => {
                let date = self.next_daily_date.unwrap_or(at.date_naive());
                return at.naive_local() >= date.and_time(self.daily_time);
            }
            UsageSyncSchedule::FiveMinutes => 5,
            UsageSyncSchedule::FifteenMinutes => 15,
            UsageSyncSchedule::ThirtyMinutes => 30,
            UsageSyncSchedule::Hourly => 60,
        };
        at.timestamp() as f64 >= last + f64::from(minutes * 60)
    }

    fn set_next_daily_date(&mut self, at: DateTime<Local>) {
        let today = at.date_naive();
        self.next_daily_date = if at.time() < self.daily_time {
            Some(today)
        } else {
            today.succ_opt()
        };
    }
}

#[derive(Default)]
pub struct UsageSyncData {
    pub scan_ready: bool,
    pub local: Option<Months>,
    local_error: Option<String>,
    cached: CachedRows,
    generation: u64,
}

impl Store {
    pub fn restore_usage_sync(&mut self) {
        self.snapshot.usage_sync = self.saved.usage_sync.snapshot(0);
        if let Some(folder) = &self.saved.usage_sync.folder {
            match usage_cloud::cached_rows(self.path.parent().unwrap(), folder) {
                Ok(rows) => self.sync_data.cached = rows,
                Err(error) => {
                    self.snapshot.usage_sync.status = UsageSyncStatus::Error;
                    self.snapshot.usage_sync.error = Some(error);
                }
            }
        }
    }

    pub fn update_local_summary(&mut self) {
        if !self.snapshot.usage_sync.enabled || !self.sync_data.scan_ready {
            return;
        }
        match aggregate_months(&self.usage_details.records) {
            Ok(months) => {
                self.sync_data.local_error = None;
                if self.sync_data.local.as_ref() != Some(&months) {
                    self.sync_data.local = Some(months);
                    self.snapshot.usage_sync.version += 1;
                }
            }
            Err(error) => self.sync_data.local_error = Some(error),
        }
    }

    fn finish_usage_sync(
        &mut self,
        result: Result<usage_cloud::Exchange, String>,
        scan_error: Option<String>,
        started: DateTime<Local>,
        daily_due: Option<NaiveTime>,
    ) {
        let (status, error) = match result {
            Ok(exchange) => {
                if let Some(rows) = exchange.rows {
                    if self.sync_data.cached.remote != rows.remote
                        || (self.sync_data.local.is_none()
                            && self.sync_data.cached.local != rows.local)
                    {
                        self.snapshot.usage_sync.version += 1;
                    }
                    self.sync_data.cached = rows;
                }
                let error = scan_error
                    .into_iter()
                    .chain(exchange.errors)
                    .collect::<Vec<_>>()
                    .join("\n");
                if !error.is_empty() {
                    let status = if exchange.read || exchange.published {
                        UsageSyncStatus::Partial
                    } else {
                        UsageSyncStatus::Error
                    };
                    (status, Some(error))
                } else if exchange.waiting {
                    (UsageSyncStatus::Waiting, None)
                } else {
                    (UsageSyncStatus::Idle, None)
                }
            }
            Err(error) => (UsageSyncStatus::Error, Some(error)),
        };
        let time = now();
        let prefs = &mut self.saved.usage_sync;
        let previous_success = prefs.last_success;
        prefs.last_attempt = Some(time);
        if prefs.schedule == UsageSyncSchedule::Daily && daily_due == Some(prefs.daily_time) {
            prefs.set_next_daily_date(started);
        }
        if status == UsageSyncStatus::Idle {
            prefs.last_success = Some(time);
        }
        self.snapshot.usage_sync.last_success_at = prefs.last_success;
        self.snapshot.usage_sync.status = status;
        self.snapshot.usage_sync.error = error;
        if let Err(error) = self.persist() {
            self.saved.usage_sync.last_success = previous_success;
            self.snapshot.usage_sync.last_success_at = previous_success;
            self.snapshot.usage_sync.error = Some(error);
            self.snapshot.usage_sync.status = UsageSyncStatus::Error;
        }
    }
}

#[tauri::command]
pub async fn get_usage_sync_rows(app: AppHandle) -> Result<tauri::ipc::Response, String> {
    let state = controller(&app);
    let store = state.store.lock().unwrap();
    let mut rows: Vec<&MinuteUsage> = Vec::new();
    if store.snapshot.usage_sync.enabled {
        let data = &store.sync_data;
        if let Some(months) = &data.local {
            rows.extend(months.values().flatten());
        } else {
            rows.extend(&data.cached.local);
        }
        rows.extend(&data.cached.remote);
    }
    serde_json::to_string(&rows)
        .map(tauri::ipc::Response::new)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn choose_usage_sync_folder(
    app: AppHandle,
    window: tauri::WebviewWindow,
) -> Result<AppSnapshot, String> {
    let state = controller(&app);
    let (title, data_dir) = {
        let store = state.store.lock().unwrap();
        let language = store.snapshot.language();
        let title = if store.snapshot.usage_sync.enabled {
            language.text(
                "选择 iCloud Drive 中的同步文件夹",
                "Choose a sync folder in iCloud Drive",
            )
        } else {
            language.text(
                "选择 iCloud Drive 中的同步文件夹\n两台 Mac 请选择同一文件夹。现有和今后的用量将按时间、服务和模型汇总同步。",
                "Choose a sync folder in iCloud Drive\nChoose the same folder on both Macs. Existing and future usage will sync as totals by time, service, and model.",
            )
        };
        (title, store.path.parent().unwrap().to_owned())
    };
    let selection = tauri::async_runtime::spawn_blocking(move || {
        window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title(title)
            .blocking_pick_folder()
            .map(|folder| {
                usage_cloud::select_folder(&folder.into_path().map_err(|e| e.to_string())?)
            })
            .transpose()
    })
    .await
    .map_err(|e| e.to_string())??;
    let Some(folder) = selection else {
        return Ok(crate::get_snapshot(app));
    };

    let io = state.sync_io.lock().await;
    let (folder, rows) = tauri::async_runtime::spawn_blocking(move || {
        let rows = usage_cloud::cached_rows(&data_dir, &folder);
        (folder, rows)
    })
    .await
    .map_err(|e| e.to_string())?;
    {
        let mut store = state.store.lock().unwrap();
        let mut saved = store.saved.clone();
        let changed = saved.usage_sync.folder.as_ref().map(|f| &f.id) != Some(&folder.id);
        if changed {
            saved.usage_sync.last_success = None;
            saved.usage_sync.set_next_daily_date(Local::now());
        }
        saved.usage_sync.folder = Some(folder);
        saved.usage_sync.last_attempt = None;
        store.commit(saved)?;
        store.sync_data.generation += 1;
        match rows {
            Ok(rows) => store.sync_data.cached = rows,
            Err(_) if changed => store.sync_data.cached = Default::default(),
            Err(_) => (),
        }
        store.snapshot.usage_sync = store
            .saved
            .usage_sync
            .snapshot(store.snapshot.usage_sync.version + 1);
        store.update_local_summary();
    }
    drop(io);
    state.emit(&app);
    run(&app, false).await;
    Ok(crate::get_snapshot(app))
}

#[tauri::command]
pub fn disable_usage_sync(app: AppHandle) -> Result<AppSnapshot, String> {
    let state = controller(&app);
    {
        let mut store = state.store.lock().unwrap();
        let mut saved = store.saved.clone();
        saved.usage_sync.folder = None;
        saved.usage_sync.last_success = None;
        store.commit(saved)?;
        store.sync_data.generation += 1;
        store.sync_data.cached = Default::default();
        store.sync_data.local = None;
        store.sync_data.local_error = None;
        store.snapshot.usage_sync = store
            .saved
            .usage_sync
            .snapshot(store.snapshot.usage_sync.version + 1);
    }
    state.emit(&app);
    Ok(crate::get_snapshot(app))
}

#[tauri::command]
pub fn save_usage_sync_schedule(
    app: AppHandle,
    schedule: UsageSyncSchedule,
    daily_time: String,
) -> Result<AppSnapshot, String> {
    let time =
        NaiveTime::parse_from_str(&daily_time, "%H:%M").map_err(|_| "请选择有效的同步时间。")?;
    let state = controller(&app);
    {
        let mut store = state.store.lock().unwrap();
        let mut saved = store.saved.clone();
        saved.usage_sync.schedule = schedule;
        saved.usage_sync.daily_time = time;
        saved.usage_sync.set_next_daily_date(Local::now());
        store.commit(saved)?;
        store.snapshot.usage_sync.schedule = schedule;
        store.snapshot.usage_sync.daily_time = time.format("%H:%M").to_string();
    }
    state.emit(&app);
    Ok(crate::get_snapshot(app))
}

pub fn start_if_due(app: &AppHandle) -> bool {
    let state = controller(app);
    if state.preview || state.paused.load(Ordering::Relaxed) {
        return false;
    }
    {
        let store = state.store.lock().unwrap();
        if store.snapshot.usage_sync.status == UsageSyncStatus::Syncing {
            return true;
        }
        if !store.saved.usage_sync.due(Local::now()) {
            return false;
        }
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move { run(&app, true).await });
    true
}

#[tauri::command]
pub async fn sync_usage_now(app: AppHandle) -> AppSnapshot {
    run(&app, false).await;
    crate::get_snapshot(app)
}

async fn run(app: &AppHandle, automatic: bool) {
    let state = controller(app);
    if state.preview || state.paused.load(Ordering::Relaxed) {
        return;
    }
    let mut finished = state.sync_finished.subscribe();
    let at = Local::now();
    let (generation, folder, data_dir, daily_due, joining) = {
        let mut store = state.store.lock().unwrap();
        let prefs = &store.saved.usage_sync;
        let Some(folder) = prefs.folder.clone() else {
            return;
        };
        let due = prefs.due(at);
        if automatic && !due {
            return;
        }
        let daily_due =
            (prefs.schedule == UsageSyncSchedule::Daily && due).then_some(prefs.daily_time);
        let status = &mut store.snapshot.usage_sync.status;
        let joining = *status == UsageSyncStatus::Syncing;
        *status = UsageSyncStatus::Syncing;
        (
            store.sync_data.generation,
            folder,
            store.path.parent().unwrap().to_owned(),
            daily_due,
            joining,
        )
    };
    if joining {
        while finished.changed().await.is_ok() {
            let store = state.store.lock().unwrap();
            if store.sync_data.generation != generation
                || store.snapshot.usage_sync.status != UsageSyncStatus::Syncing
            {
                break;
            }
        }
        return;
    }
    state.emit(app);
    let scan = read_usage(app, UsageRead::Incremental).await;
    let io = state.sync_io.lock().await;
    let inputs = {
        let store = state.store.lock().unwrap();
        if store.sync_data.generation != generation || state.paused.load(Ordering::Relaxed) {
            None
        } else {
            let data = &store.sync_data;
            let error = scan
                .err()
                .or_else(|| {
                    (!data.scan_ready).then(|| "本机用量读取未完成，已保留上次汇总。".to_owned())
                })
                .or_else(|| data.local_error.clone());
            Some((
                if error.is_none() {
                    data.local.clone()
                } else {
                    None
                },
                error,
            ))
        }
    };
    if let Some((local, scan_error)) = inputs {
        let result = tauri::async_runtime::spawn_blocking(move || {
            usage_cloud::exchange(&data_dir, &folder, local)
        })
        .await
        .map_err(|e| e.to_string())
        .and_then(|result| result);
        let mut store = state.store.lock().unwrap();
        if store.sync_data.generation == generation {
            store.finish_usage_sync(result, scan_error, at, daily_due);
        }
    } else {
        let mut store = state.store.lock().unwrap();
        if store.sync_data.generation == generation {
            store.snapshot.usage_sync.status = UsageSyncStatus::Idle;
        }
    }
    drop(io);
    state.sync_finished.send_modify(|n| *n += 1);
    state.emit(app);
}
