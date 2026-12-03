use quota_core::usage_sync::{valid_device_id, valid_month, MinuteUsage, MonthPartition};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Default)]
pub struct CachedRows {
    pub local: Vec<MinuteUsage>,
    pub remote: Vec<MinuteUsage>,
}

#[derive(Default)]
pub struct Exchange {
    pub rows: Option<CachedRows>,
    pub errors: Vec<String>,
    pub published: bool,
    pub read: bool,
}

type Months = BTreeMap<String, MonthPartition>;

#[derive(Serialize, Deserialize)]
struct LocalCache {
    device_id: String,
    months: Months,
}

#[derive(Default, Serialize, Deserialize)]
struct FolderCache {
    published: BTreeMap<String, u64>,
    devices: BTreeMap<String, Months>,
}

fn check_folder(path: &Path) -> Result<(), String> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err("同步位置不是文件夹，请重新选择。".into()),
        Err(error) => Err(format!("无法访问同步文件夹，请重新选择。{error}")),
    }
}

pub fn select_folder(path: &Path) -> Result<PathBuf, String> {
    check_folder(path)?;
    Ok(path.to_owned())
}

impl FolderCache {
    fn path(data_dir: &Path, folder: &Path) -> PathBuf {
        let key = Sha256::digest(folder.as_os_str().as_encoded_bytes());
        data_dir.join(format!("usage-sync/folders/{key:x}.json"))
    }
}

fn load_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| "用量同步缓存格式无效。".into()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

impl LocalCache {
    fn path(data_dir: &Path) -> PathBuf {
        data_dir.join("usage-sync/local.json")
    }

    fn revised(&self, mut months: BTreeMap<String, Vec<MinuteUsage>>) -> Option<Self> {
        // A successfully scanned month disappearing is a new, empty partition.
        for month in self.months.keys() {
            months.entry(month.clone()).or_default();
        }
        let mut changed = false;
        let now = chrono::Utc::now().timestamp();
        let mut partitions = Months::new();
        for (month, rows) in months {
            let previous = self.months.get(&month);
            let (revision, generated_at) = match previous {
                Some(p) if p.rows == rows => (p.revision, p.generated_at),
                previous => {
                    changed = true;
                    (previous.map_or(1, |p| p.revision + 1), now)
                }
            };
            partitions.insert(
                month.clone(),
                MonthPartition {
                    schema_version: 1,
                    device_id: self.device_id.clone(),
                    month,
                    revision,
                    generated_at,
                    rows,
                },
            );
        }
        changed.then(|| Self {
            device_id: self.device_id.clone(),
            months: partitions,
        })
    }
}

fn collect_rows(local: Months, peers: BTreeMap<String, Months>) -> CachedRows {
    CachedRows {
        local: local.into_values().flat_map(|p| p.rows).collect(),
        remote: peers
            .into_values()
            .flat_map(|months| months.into_values().flat_map(|p| p.rows))
            .collect(),
    }
}

pub fn cached_rows(data_dir: &Path, folder: &Path) -> Result<CachedRows, String> {
    let local = load_json::<LocalCache>(&LocalCache::path(data_dir))?;
    let cache = load_json::<FolderCache>(&FolderCache::path(data_dir, folder))?.unwrap_or_default();
    Ok(collect_rows(
        local.map(|l| l.months).unwrap_or_default(),
        cache.devices,
    ))
}

fn cloud_subdir(parent: &Path, name: &str, create: bool) -> Result<Option<PathBuf>, String> {
    let path = parent.join(name);
    match path.symlink_metadata() {
        Ok(m) if m.is_dir() => Ok(Some(path)),
        Ok(_) => Err("同步目录中的项目不是文件夹。".into()),
        Err(e) if e.kind() == ErrorKind::NotFound && create => {
            fs::create_dir(&path).map_err(|e| e.to_string())?;
            Ok(Some(path))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn namespace(folder: &Path, create: bool) -> Result<Option<PathBuf>, String> {
    let Some(app) = cloud_subdir(folder, "CodexQuota", create)? else {
        return Ok(None);
    };
    cloud_subdir(&app, "v1", create)
}

fn list(path: &Path, errors: &mut Vec<String>) -> Result<Vec<fs::DirEntry>, String> {
    let entries = fs::read_dir(path).map_err(|e| e.to_string())?;
    Ok(entries
        .filter_map(|entry| match entry {
            Ok(entry) => Some(entry),
            Err(error) => {
                errors.push(error.to_string());
                None
            }
        })
        .collect())
}

fn publish(
    folder: &Path,
    local: &LocalCache,
    published: &mut BTreeMap<String, u64>,
    outcome: &mut Exchange,
) -> Result<bool, String> {
    let version_dir = namespace(folder, true)?.ok_or("无法创建同步目录。")?;
    let own_dir =
        cloud_subdir(&version_dir, &local.device_id, true)?.ok_or("无法创建设备目录。")?;
    let mut changed = false;
    let mut complete = true;
    for (month, part) in &local.months {
        let path = own_dir.join(format!("{month}.json"));
        if published.get(month) == Some(&part.revision) {
            match path.try_exists() {
                Ok(true) => {
                    outcome.published = true;
                    continue;
                }
                Ok(false) => (),
                Err(error) => {
                    complete = false;
                    outcome.errors.push(format!("{month}.json: {error}"));
                    continue;
                }
            }
        }
        match quota_core::write_json_atomic_in_dir(&path, part) {
            Ok(()) => {
                published.insert(month.clone(), part.revision);
                changed = true;
                outcome.published = true;
            }
            Err(e) => {
                complete = false;
                outcome.errors.push(e);
            }
        }
    }
    outcome.published |= complete;
    Ok(changed)
}

fn receive(
    folder: &Path,
    own_id: &str,
    cache: &mut FolderCache,
    outcome: &mut Exchange,
) -> Result<bool, String> {
    let Some(root) = namespace(folder, false)? else {
        outcome.read = true;
        return Ok(false);
    };
    let mut changed = false;
    let errors_before = outcome.errors.len();
    for device_dir in list(&root, &mut outcome.errors)? {
        let device = device_dir.file_name().to_string_lossy().into_owned();
        if !valid_device_id(&device) || device == own_id {
            continue;
        }
        let entries = device_dir
            .file_type()
            .map_err(|e| e.to_string())
            .and_then(|kind| {
                if kind.is_dir() {
                    list(&device_dir.path(), &mut outcome.errors)
                } else {
                    Ok(vec![])
                }
            });
        let entries = match entries {
            Ok(entries) => entries,
            Err(e) => {
                outcome.errors.push(e);
                continue;
            }
        };
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(month) = name.strip_suffix(".json").filter(|s| valid_month(s)) else {
                continue;
            };
            match entry.file_type() {
                Ok(t) if !t.is_file() => continue,
                Err(e) => {
                    outcome.errors.push(e.to_string());
                    continue;
                }
                _ => (),
            }
            let partition = fs::read(entry.path())
                .map_err(|e| format!("{device}/{name}: {e}"))
                .and_then(|bytes| MonthPartition::from_bytes(&bytes, &device, month));
            match partition {
                Ok(new) => {
                    outcome.read = true;
                    let months = cache.devices.entry(device.clone()).or_default();
                    if months.get(month).is_none_or(|p| new.revision > p.revision) {
                        months.insert(month.to_owned(), new);
                        changed = true;
                    }
                }
                Err(e) => outcome.errors.push(e),
            }
        }
    }
    outcome.read |= errors_before == outcome.errors.len();
    Ok(changed)
}

pub fn exchange(
    data_dir: &Path,
    folder: &Path,
    local: Option<BTreeMap<String, Vec<MinuteUsage>>>,
) -> Result<Exchange, String> {
    let path = LocalCache::path(data_dir);
    let existing = load_json::<LocalCache>(&path)?;
    let new_device = existing.is_none();
    let mut own = existing.unwrap_or_else(|| LocalCache {
        device_id: Uuid::new_v4().to_string(),
        months: Months::new(),
    });
    let mut outcome = Exchange::default();
    let mut can_publish = local.is_some();
    let proposed = local.and_then(|months| own.revised(months));
    if new_device || proposed.is_some() {
        // A revision becomes publishable only after it is saved locally.
        match quota_core::write_json_atomic(&path, proposed.as_ref().unwrap_or(&own)) {
            Ok(()) => {
                if let Some(revision) = proposed {
                    own = revision;
                }
            }
            Err(error) if new_device => return Err(error),
            Err(error) => {
                can_publish = false;
                outcome.errors.push(error);
            }
        }
    }

    let cache_path = FolderCache::path(data_dir, folder);
    let mut cache = match load_json::<FolderCache>(&cache_path) {
        Ok(cache) => Some(cache.unwrap_or_default()),
        Err(error) => {
            outcome.errors.push(error);
            None
        }
    };
    let mut dirty = false;
    match check_folder(folder) {
        Ok(()) => {
            if can_publish {
                // Local revisions can still be published while the peer cache is unavailable.
                let mut unpublished = BTreeMap::new();
                let receipts = cache
                    .as_mut()
                    .map_or(&mut unpublished, |c| &mut c.published);
                match publish(folder, &own, receipts, &mut outcome) {
                    Ok(changed) => dirty = changed,
                    Err(e) => outcome.errors.push(e),
                }
            }
            if let Some(cache) = &mut cache {
                match receive(folder, &own.device_id, cache, &mut outcome) {
                    Ok(changed) => dirty |= changed,
                    Err(e) => outcome.errors.push(e),
                }
            }
        }
        Err(e) => outcome.errors.push(e),
    }
    if let Some(cache) = cache {
        if dirty {
            if let Err(error) = quota_core::write_json_atomic(&cache_path, &cache) {
                outcome.errors.push(error);
                return Ok(outcome);
            }
        }
        outcome.rows = Some(collect_rows(own.months, cache.devices));
    }
    Ok(outcome)
}
