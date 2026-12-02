use block2::StackBlock;
use objc2::{rc::Retained, AnyThread};
use objc2_foundation::{
    NSData, NSFileCoordinator, NSFileCoordinatorReadingOptions, NSFileCoordinatorWritingOptions,
    NSFileManager, NSString, NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions,
    NSURLResourceKey, NSURLUbiquitousItemDownloadingStatusCurrent,
    NSURLUbiquitousItemDownloadingStatusKey, NSURLVolumeUUIDStringKey, NSURL, NSUUID,
};
use quota_core::usage_sync::{valid_device_id, valid_month, MinuteUsage, MonthPartition};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    ptr::NonNull,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudFolder {
    pub id: String,
    pub name: String,
    bookmark: Vec<u8>,
}

#[derive(Default)]
pub struct CachedRows {
    pub local: Vec<MinuteUsage>,
    pub remote: Vec<MinuteUsage>,
}

#[derive(Default)]
pub struct Exchange {
    pub rows: Option<CachedRows>,
    pub waiting: bool,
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
    folder_id: String,
    published: BTreeMap<String, u64>,
    devices: BTreeMap<String, Months>,
}

fn string_property(
    url: &NSURL,
    key: &NSURLResourceKey,
) -> Result<Option<Retained<NSString>>, String> {
    let mut value = None;
    // Both resource keys used here have NSString values in Foundation.
    unsafe { url.getResourceValue_forKey_error(&mut value, key) }
        .map_err(|e| e.localizedDescription().to_string())?;
    value
        .map(|v| {
            v.downcast::<NSString>()
                .map_err(|_| "iCloud 文件属性无效。".to_owned())
        })
        .transpose()
}

fn folder_id(url: &NSURL) -> Result<String, String> {
    let path = url.to_file_path().ok_or("同步目录路径无效。")?;
    let metadata = fs::metadata(path).map_err(|e| e.to_string())?;
    if !metadata.is_dir() || !NSFileManager::defaultManager().isUbiquitousItemAtURL(url) {
        return Err("请选择 iCloud Drive 中的文件夹。".into());
    }
    let volume = string_property(url, unsafe { NSURLVolumeUUIDStringKey })?
        .ok_or("无法识别同步目录所在的卷。")?;
    Ok(format!("{}-{}", volume, metadata.ino()))
}

pub fn select_folder(path: &Path) -> Result<CloudFolder, String> {
    let url = NSURL::from_directory_path(path).ok_or("同步目录路径无效。")?;
    let id = folder_id(&url)?;
    // The shipped ad-hoc app runs outside App Sandbox and uses a normal Finder bookmark.
    let bookmark = url
        .bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
            NSURLBookmarkCreationOptions::WithoutImplicitSecurityScope,
            None,
            None,
        )
        .map_err(|e| e.localizedDescription().to_string())?;
    Ok(CloudFolder {
        id,
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        bookmark: bookmark.to_vec(),
    })
}

impl CloudFolder {
    fn resolve(&self) -> Result<PathBuf, String> {
        let url = unsafe {
            NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
                &NSData::with_bytes(&self.bookmark),
                NSURLBookmarkResolutionOptions::WithoutUI
                    | NSURLBookmarkResolutionOptions::WithoutMounting,
                None,
                std::ptr::null_mut(),
            )
        }
        .map_err(|_| "无法打开同步文件夹，请重新选择。")?;
        if folder_id(&url)? != self.id {
            return Err("同步文件夹已更换，请重新选择。".into());
        }
        url.to_file_path()
            .ok_or_else(|| "同步目录路径无效。".into())
    }
}

impl FolderCache {
    fn path(data_dir: &Path) -> PathBuf {
        data_dir.join("usage-sync/active-folder.json")
    }

    fn load(data_dir: &Path, folder: &CloudFolder) -> Result<(Self, bool), String> {
        let current = load_json::<Self>(&Self::path(data_dir))?;
        Ok(match current.filter(|c| c.folder_id == folder.id) {
            Some(cache) => (cache, false),
            None => (
                Self {
                    folder_id: folder.id.clone(),
                    ..Self::default()
                },
                true,
            ),
        })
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

pub fn cached_rows(data_dir: &Path, folder: &CloudFolder) -> Result<CachedRows, String> {
    let local = load_json::<LocalCache>(&LocalCache::path(data_dir))?;
    let (cache, _) = FolderCache::load(data_dir, folder)?;
    Ok(collect_rows(
        local.map(|l| l.months).unwrap_or_default(),
        cache.devices,
    ))
}

enum Access {
    Metadata,
    Read,
    CreateDirectory,
    Replace,
}

fn coordinated<T>(
    path: &Path,
    access: Access,
    action: impl Fn(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let url = NSURL::from_file_path(path).ok_or("同步文件路径无效。")?;
    let result = RefCell::new(None);
    let accessor = StackBlock::new(|url: NonNull<NSURL>| {
        // The coordinator lends this URL for this synchronous accessor only.
        let path = unsafe { url.as_ref() }
            .to_file_path()
            .ok_or_else(|| "同步文件路径无效。".to_owned());
        result.replace(Some(path.and_then(|p| action(&p))));
    });
    let coordinator = NSFileCoordinator::initWithFilePresenter(NSFileCoordinator::alloc(), None);
    let mut error = None;
    match access {
        Access::Read | Access::Metadata => {
            let options = if matches!(access, Access::Metadata) {
                NSFileCoordinatorReadingOptions::ImmediatelyAvailableMetadataOnly
            } else {
                NSFileCoordinatorReadingOptions::WithoutChanges
            };
            coordinator.coordinateReadingItemAtURL_options_error_byAccessor(
                &url,
                options,
                Some(&mut error),
                &accessor,
            );
        }
        Access::CreateDirectory | Access::Replace => {
            let options = if matches!(access, Access::Replace) {
                NSFileCoordinatorWritingOptions::ForReplacing
            } else {
                NSFileCoordinatorWritingOptions::empty()
            };
            coordinator.coordinateWritingItemAtURL_options_error_byAccessor(
                &url,
                options,
                Some(&mut error),
                &accessor,
            );
        }
    }
    result.into_inner().unwrap_or_else(|| {
        Err(error
            .map(|e| e.localizedDescription().to_string())
            .unwrap_or_else(|| "无法协调用量同步文件。".into()))
    })
}

fn cloud_subdir(parent: &Path, name: &str, create: bool) -> Result<Option<PathBuf>, String> {
    let path = parent.join(name);
    match path.symlink_metadata() {
        Ok(m) if m.is_dir() => Ok(Some(path)),
        Ok(_) => Err("同步目录中的项目不是文件夹。".into()),
        Err(e) if e.kind() == ErrorKind::NotFound && create => {
            coordinated(&path, Access::CreateDirectory, |dir| {
                fs::create_dir_all(dir).map_err(|e| e.to_string())
            })?;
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

fn list(path: &Path) -> Result<Vec<fs::DirEntry>, String> {
    coordinated(path, Access::Metadata, |dir| {
        fs::read_dir(dir)
            .and_then(|entries| entries.collect())
            .map_err(|e| e.to_string())
    })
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
        let filename = format!("{month}.json");
        let path = own_dir.join(&filename);
        if published.get(month) == Some(&part.revision)
            && (path.try_exists().map_err(|e| e.to_string())?
                || own_dir
                    .join(format!(".{filename}.icloud"))
                    .try_exists()
                    .map_err(|e| e.to_string())?)
        {
            outcome.published = true;
            continue;
        }
        match coordinated(&path, Access::Replace, |to| {
            quota_core::write_json_atomic(to, part)
        }) {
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

fn receive_partition(
    device: &str,
    month: &str,
    path: &Path,
    placeholder: bool,
) -> Result<Option<MonthPartition>, String> {
    let url = NSURL::from_file_path(path).ok_or("同步文件路径无效。")?;
    if placeholder
        || string_property(&url, unsafe { NSURLUbiquitousItemDownloadingStatusKey })?
            .is_some_and(|s| &*s != unsafe { NSURLUbiquitousItemDownloadingStatusCurrent })
    {
        NSFileManager::defaultManager()
            .startDownloadingUbiquitousItemAtURL_error(&url)
            .map_err(|e| e.localizedDescription().to_string())?;
        return Ok(None);
    }
    coordinated(path, Access::Read, |file| {
        let bytes = fs::read(file).map_err(|e| e.to_string())?;
        MonthPartition::from_bytes(&bytes, device, month).map(Some)
    })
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
    for device_dir in list(&root)? {
        let device = device_dir.file_name().to_string_lossy().into_owned();
        if !valid_device_id(&device) || device == own_id {
            continue;
        }
        let entries = device_dir
            .file_type()
            .map_err(|e| e.to_string())
            .and_then(|kind| {
                if kind.is_dir() {
                    list(&device_dir.path())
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
            let hidden = name
                .strip_prefix('.')
                .and_then(|n| n.strip_suffix(".icloud"));
            let Some(month) = hidden
                .unwrap_or(&name)
                .strip_suffix(".json")
                .filter(|s| valid_month(s))
            else {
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
            let path = device_dir.path().join(format!("{month}.json"));
            match receive_partition(&device, month, &path, hidden.is_some()) {
                Ok(Some(new)) => {
                    outcome.read = true;
                    let months = cache.devices.entry(device.clone()).or_default();
                    if months.get(month).is_none_or(|p| new.revision > p.revision) {
                        months.insert(month.to_owned(), new);
                        changed = true;
                    }
                }
                Ok(None) => outcome.waiting = true,
                Err(e) => outcome.errors.push(e),
            }
        }
    }
    outcome.read |= errors_before == outcome.errors.len() && !outcome.waiting;
    Ok(changed)
}

pub fn exchange(
    data_dir: &Path,
    folder: &CloudFolder,
    local: Option<BTreeMap<String, Vec<MinuteUsage>>>,
) -> Result<Exchange, String> {
    let path = LocalCache::path(data_dir);
    let existing = load_json::<LocalCache>(&path)?;
    let new_device = existing.is_none();
    let mut own = existing.unwrap_or_else(|| LocalCache {
        device_id: NSUUID::UUID().UUIDString().to_string().to_ascii_lowercase(),
        months: Months::new(),
    });
    let mut outcome = Exchange::default();
    let mut can_publish = local.is_some();
    let proposed = local.and_then(|months| own.revised(months));
    if new_device || proposed.is_some() {
        // A revision becomes publishable only after it is durable on this Mac.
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

    let mut cache = match FolderCache::load(data_dir, folder) {
        Ok(cache) => Some(cache),
        Err(error) => {
            outcome.errors.push(error);
            None
        }
    };
    match folder.resolve() {
        Ok(dir) => {
            let mut receipts_changed = false;
            if can_publish {
                // Local revisions can still be published while the peer cache is unavailable.
                let mut unpublished = BTreeMap::new();
                let receipts = cache
                    .as_mut()
                    .map_or(&mut unpublished, |(c, _)| &mut c.published);
                match publish(&dir, &own, receipts, &mut outcome) {
                    Ok(changed) => receipts_changed = changed,
                    Err(e) => outcome.errors.push(e),
                }
            }
            if let Some((cache, dirty)) = &mut cache {
                match receive(&dir, &own.device_id, cache, &mut outcome) {
                    Ok(changed) => *dirty |= changed,
                    Err(e) => outcome.errors.push(e),
                }
                *dirty |= receipts_changed;
            }
        }
        Err(e) => outcome.errors.push(e),
    }
    if let Some((cache, dirty)) = cache {
        if dirty {
            if let Err(error) = quota_core::write_json_atomic(&FolderCache::path(data_dir), &cache)
            {
                outcome.errors.push(error);
                return Ok(outcome);
            }
        }
        outcome.rows = Some(collect_rows(own.months, cache.devices));
    }
    Ok(outcome)
}
