// Log formats and deduplication adapted from nanvon/cc-bar (MIT).
// Copyright (c) 2026 nanvon. See Resources/ThirdPartyNotices/cc-bar-LICENSE.txt.
use crate::{parse_timestamp, project::main_project_path, write_json_atomic, SWIFT_EPOCH_OFFSET};
use serde::{de::{MapAccess, Visitor}, ser::SerializeMap, Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UsageTokens {
    pub input: u64,
    pub output: u64,
    pub cached: u64,
    pub cache_write: u64,
    #[serde(default)]
    pub cache_write_long: u64,
    pub cache_write_reported: Option<bool>,
    pub input_reported: Option<bool>,
    pub output_reported: Option<bool>,
    pub cached_reported: Option<bool>,
}

impl UsageTokens {
    fn same_counts(&self, other: &Self) -> bool {
        self.input == other.input
            && self.output == other.output
            && self.cached == other.cached
            && self.cache_write == other.cache_write
            && self.cache_write_long == other.cache_write_long
    }

    pub fn complete(&self) -> bool {
        self.input_reported != Some(false)
            && self.output_reported != Some(false)
            && self.cached_reported != Some(false)
    }
    pub fn total(&self) -> u64 {
        self.input + self.output + self.cached + self.cache_write
    }
    pub fn cache_hit_rate(&self) -> Option<f64> {
        let incoming = self.input + self.cached + self.cache_write;
        (incoming > 0).then(|| self.cached as f64 / incoming as f64)
    }
    pub fn reported_cache_write(&self) -> Option<u64> {
        (self.cache_write_reported == Some(true) || self.cache_write > 0)
            .then_some(self.cache_write)
    }
    pub(crate) fn valid_history(&self) -> bool {
        [self.input, self.output, self.cached, self.cache_write]
            .iter()
            .all(|n| *n < i64::MAX as u64 / 16)
            && self.cache_write_long <= self.cache_write
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UsageRecord {
    pub id: String,
    pub service: String,
    pub session: String,
    pub project: String,
    pub model: String,
    pub date: f64,
    pub tokens: UsageTokens,
    pub service_tier: String,
    #[serde(rename = "isUSOnly")]
    pub is_us_only: bool,
    pub service_tier_reported: Option<bool>,
    pub estimated_duration: Option<f64>,
    pub estimated_first_token: Option<f64>,
}

impl UsageRecord {
    pub fn estimated_output_tokens_per_second(&self) -> Option<f64> {
        self.estimated_duration
            .filter(|duration| self.tokens.output >= 200 && *duration >= 1.0)
            .map(|duration| self.tokens.output as f64 / duration)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageScan {
    pub records: Arc<Vec<Arc<UsageRecord>>>,
    #[serde(default)]
    pub codex_thread_parents: BTreeMap<String, String>,
    #[serde(default)]
    pub local_codex_threads: BTreeSet<String>,
    pub project_roots: BTreeMap<String, String>,
    pub warnings: Vec<String>,
    pub history_error: Option<String>,
    pub file_count: usize,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AntigravityImportResult {
    pub imported_records: usize,
    pub skipped_sessions: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UsageHistory {
    version: u32,
    records: HistoryRecords,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    codex_fork_replays: BTreeMap<String, Vec<f64>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    antigravity_import_times: BTreeMap<String, SystemTime>,
    #[serde(default)]
    project_roots: BTreeMap<String, String>,
    // 未接入服务的旧记录及其他元数据保持原值，不参与展示。
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

#[derive(Clone, Default)]
struct HistoryRecords {
    supported: BTreeMap<String, Arc<UsageRecord>>,
    other: BTreeMap<String, Value>,
}

impl<'de> Deserialize<'de> for HistoryRecords {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct RecordsVisitor;
        impl<'de> Visitor<'de> for RecordsVisitor {
            type Value = HistoryRecords;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a map of usage records")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut records = HistoryRecords::default();
                while let Some((id, value)) = map.next_entry::<String, Value>()? {
                    let service = value.get("service").and_then(Value::as_str);
                    if service == Some("codex") || (service == Some("antigravity") && id.starts_with("antigravity:v2:")) {
                        let mut record: UsageRecord = serde_json::from_value(value).map_err(serde::de::Error::custom)?;
                        record.date += SWIFT_EPOCH_OFFSET;
                        records.supported.insert(id, Arc::new(record));
                    } else {
                        records.other.insert(id, value);
                    }
                }
                Ok(records)
            }
        }
        deserializer.deserialize_map(RecordsVisitor)
    }
}

impl Serialize for HistoryRecords {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.supported.len() + self.other.len()))?;
        for (id, record) in &self.supported {
            let mut value = serde_json::to_value(record).map_err(serde::ser::Error::custom)?;
            value["date"] = Value::from(record.date - SWIFT_EPOCH_OFFSET);
            map.serialize_entry(id, &value)?;
        }
        for (id, value) in &self.other {
            map.serialize_entry(id, value)?;
        }
        map.end()
    }
}

impl Default for UsageHistory {
    fn default() -> Self {
        Self {
            version: 1,
            records: HistoryRecords::default(),
            codex_fork_replays: BTreeMap::new(),
            antigravity_import_times: BTreeMap::new(),
            project_roots: BTreeMap::new(),
            extra: BTreeMap::new(),
        }
    }
}

impl UsageHistory {
    fn load(path: &Path) -> Result<Self, String> {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(_) => return Err("已保存历史无法读取，原文件已保留；当前仅显示现存日志。".into()),
        };
        let history: Self = serde_json::from_reader(BufReader::new(file))
            .map_err(|_| "已保存历史无法读取，原文件已保留；当前仅显示现存日志。")?;
        if history.version != 1 {
            return Err("历史版本暂不兼容，原文件已保留；当前仅显示现存日志。".into());
        }
        if history.records.supported.values().any(|record| !record.tokens.valid_history()) {
            return Err("已保存历史包含无效用量，原文件已保留。".into());
        }
        Ok(history)
    }
}

struct CodexLogRecord {
    usage: Arc<UsageRecord>,
    model_from_event: bool,
    request: Option<(String, Option<String>)>,
}

struct CachedFile {
    size: u64,
    modified: SystemTime,
    identifier: Option<file_id::FileId>,
    records: Vec<CodexLogRecord>,
    invalid_lines: usize,
    complete_through: Option<f64>,
    continuation: Option<(String, String)>,
    thread_parent: Option<(String, String)>,
    offset: u64,
    complete_record_count: usize,
    complete_invalid_lines: usize,
    context: ParseContext,
}

#[derive(Clone)]
struct ParseContext {
    session: String,
    local_thread: Option<String>,
    continuation: Option<(String, String)>,
    thread_parent: Option<(String, String)>,
    legacy_fork: Option<(String, f64)>,
    latest_event: Option<f64>,
    emitter: String,
    project: String,
    model: String,
    saw_meta: bool,
    service_tier: String,
    service_tier_reported: bool,
    timer: RequestTimer,
    previous_signature: Option<String>,
    line_number: usize,
}

pub struct LocalUsageReader {
    codex_home: PathBuf,
    history_path: PathBuf,
    cache: HashMap<PathBuf, CachedFile>,
    history: UsageHistory,
    ordered: Arc<Vec<Arc<UsageRecord>>>,
    history_dirty: bool,
    history_loaded: bool,
    antigravity: crate::antigravity_usage::AntigravityUsageReader,
}

impl LocalUsageReader {
    pub fn new(codex_home: PathBuf, gemini_home: PathBuf, history_path: PathBuf) -> Self {
        Self::with_t3_home(codex_home, gemini_home, history_path, None)
    }

    pub fn with_t3_home(
        codex_home: PathBuf,
        gemini_home: PathBuf,
        history_path: PathBuf,
        t3_home: Option<PathBuf>,
    ) -> Self {
        Self {
            codex_home,
            history_path,
            cache: HashMap::new(),
            history: UsageHistory::default(),
            ordered: Arc::default(),
            history_dirty: false,
            history_loaded: false,
            antigravity: crate::antigravity_usage::AntigravityUsageReader::new(gemini_home, t3_home),
        }
    }
    pub fn clear_history(&mut self, service: &str) -> Result<(), String> {
        if !["codex", "antigravity"].contains(&service) {
            return Err("请选择要清除历史的服务。".into());
        }
        let mut history = UsageHistory::load(&self.history_path)?;
        if service == "codex" {
            history.codex_fork_replays.clear();
            if self.history_loaded {
                history.antigravity_import_times.clone_from(&self.history.antigravity_import_times);
            }
        } else {
            history.antigravity_import_times.clear();
            if self.history_loaded {
                history.codex_fork_replays.clone_from(&self.history.codex_fork_replays);
            }
        }
        history.records.supported.retain(|_, record| record.service != service);
        history.records.other
            .retain(|_, value| value.get("service").and_then(Value::as_str) != Some(service));
        // Include the other service's in-memory observations in the same atomic write.
        for (id, record) in &self.history.records.supported {
            if record.service != service {
                history.records.supported.insert(id.clone(), record.clone());
            }
        }
        let projects: BTreeSet<_> = history.records.other.values()
            .filter_map(|value| value.get("project").and_then(Value::as_str))
            .chain(history.records.supported.values().map(|record| record.project.as_str()))
            .collect();
        history
            .project_roots
            .retain(|project, _| projects.contains(project.as_str()));
        if history.records.supported.is_empty() && history.records.other.is_empty() {
            match fs::remove_file(&self.history_path) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(_) => return Err("无法清除已保存历史。".into()),
            }
            history = UsageHistory::default();
        } else {
            write_json_atomic(&self.history_path, &history)?;
        }
        self.history_dirty = false;
        self.history = history;
        self.ordered = Arc::default();
        self.history_loaded = true;
        if service == "codex" { self.cache.clear(); }
        else { self.antigravity.clear_cache(); }
        Ok(())
    }

    pub fn import_antigravity(&mut self, root: &Path) -> Result<AntigravityImportResult, String> {
        if !self.history_loaded {
            self.history = UsageHistory::load(&self.history_path)?;
            self.history_loaded = true;
        }
        let scan = crate::antigravity_usage::AntigravityUsageReader::read_instance(root)?;
        let mut result = AntigravityImportResult { warnings: scan.warnings, ..Default::default() };
        if scan.records.is_empty() {
            return Ok(result);
        }
        let mut known = self.antigravity.known_sessions()?;
        known.extend(self.history.records.supported.values()
            .filter(|record| record.service == "antigravity").map(|record| record.session.clone()));
        let mut imported = scan.source_times;
        imported.retain(|session, _| {
            if known.contains(session) {
                result.skipped_sessions.push(session.clone());
                return false;
            }
            if scan.ambiguous_sessions.contains(session) {
                result.warnings.push(format!(
                    "Antigravity：会话 {session} 的生成索引与步骤无法对应，已跳过整个会话。"
                ));
                return false;
            }
            true
        });
        if imported.is_empty() {
            return Ok(result);
        }
        let mut history = self.history.clone();
        for record in scan.records.into_iter().filter(|record| imported.contains_key(&record.session)) {
            history.records.supported.insert(record.id.clone(), record);
            result.imported_records += 1;
        }
        history.antigravity_import_times.extend(imported);
        write_json_atomic(&self.history_path, &history)?;
        self.history = history;
        self.history_dirty = false;
        Ok(result)
    }
    pub fn scan(&mut self, rescan: bool) -> UsageScan {
        if rescan {
            self.cache.clear();
        }
        let mut result = UsageScan::default();
        let reload = !self.history_loaded;
        if reload {
            match UsageHistory::load(&self.history_path) {
                Ok(history) => {
                    self.history = history;
                    self.history_loaded = true;
                    self.history_dirty = false;
                }
                Err(error) => {
                    result.history_error = Some(error);
                    self.history.records.supported.clear();
                }
            }
        }
        let mut records = std::mem::take(&mut self.history.records.supported);
        let mut records_changed = false;
        let mut codex_changed = reload || rescan;
        let mut files = Vec::new();
        let mut failures = 0;
        for name in ["sessions", "archived_sessions"] {
            let root = self.codex_home.join(name);
            match root.try_exists() {
                Ok(true) => collect_files(&root, &mut files, &mut failures),
                Ok(false) => {}
                Err(_) => failures += 1,
            }
        }
        // 父会话优先，fork 重放不把已发生用量挪到未来。
        files.sort_by(|a, b| a.file_name().cmp(&b.file_name()).then_with(|| a.cmp(b)));
        let alive: BTreeSet<_> = files.iter().collect();
        let mut invalid = 0;
        let mut continuations = BTreeMap::new();
        let sessions = self.codex_home.join("sessions");
        for file in &files {
            match self.read_file(file, &records) {
                Ok(saved) => {
                    if let Some(saved) = saved {
                        codex_changed = true;
                        self.cache.insert(file.clone(), saved);
                    }
                    if file.starts_with(&sessions) {
                        if let Some(thread) = &self.cache[file].context.local_thread {
                            result.local_codex_threads.insert(thread.clone());
                        }
                    }
                    result.file_count += 1;
                }
                Err(_) => failures += 1,
            }
        }
        let cached = self.cache.len();
        self.cache.retain(|file, _| alive.contains(file));
        codex_changed |= self.cache.len() != cached;
        self.history_dirty |= codex_changed && update_legacy_fork_replays(
            &self.cache, &self.codex_home.join("archived_sessions"), &mut self.history.codex_fork_replays,
        );
        for (id, dates) in &self.history.codex_fork_replays {
            if records.get(id).is_some_and(|old| dates.contains(&old.date)) {
                records.remove(id);
                records_changed = true;
            }
        }
        for saved in files.iter().filter_map(|file| self.cache.get(file)) {
            invalid += saved.invalid_lines;
            if let Some((segment, thread)) = &saved.continuation {
                continuations.insert(segment.clone(), thread.clone());
            }
            if let Some((child, parent)) = &saved.thread_parent {
                result.codex_thread_parents.insert(child.clone(), parent.clone());
            }
            if !codex_changed { continue; }
            for record in &saved.records {
                let replayed = self.history.codex_fork_replays.get(&record.usage.id)
                    .is_some_and(|dates| dates.contains(&record.usage.date));
                if !replayed {
                    records_changed |= merge_record(&mut records, record);
                }
            }
        }
        if codex_changed && !continuations.is_empty() {
            for record in records.values_mut().filter(|record| record.service == "codex") {
                if let Some(thread) = continuations.get(&record.session) {
                    if record.session != *thread {
                        Arc::make_mut(record).session.clone_from(thread);
                        records_changed = true;
                    }
                }
            }
        }
        let antigravity = self.antigravity.scan(rescan, &self.history.antigravity_import_times, &records);
        for (session, modified) in antigravity.source_times {
            if let Some(previous) = self.history.antigravity_import_times.get_mut(&session) {
                *previous = modified;
                self.history_dirty = true;
            }
        }
        result.file_count += antigravity.file_count;
        result.warnings.extend(antigravity.warnings);
        for id in antigravity.replaced_ids {
            records_changed |= records.remove(&id).is_some();
        }
        for mut record in antigravity.records {
            if let Some(old) = records.get(&record.id) {
                if Arc::ptr_eq(old, &record) { continue; }
                crate::antigravity_usage::complete_record(&mut record, old);
                if old == &record { continue; }
            }
            records.insert(record.id.clone(), record);
            records_changed = true;
        }
        let mut projects = BTreeSet::new();
        for record in records.values() {
            projects.insert(record.project.as_str());
        }
        for project in projects {
            if let Some(root) = main_project_path(project)
                .or_else(|| self.history.project_roots.get(project).cloned())
            {
                result.project_roots.insert(project.to_owned(), root);
            }
        }
        self.history_dirty |= records_changed;
        if records_changed || reload || self.ordered.len() != records.len() {
            let mut ordered: Vec<_> = records.values().map(Arc::clone).collect();
            ordered.sort_unstable_by(|a, b| a.date.total_cmp(&b.date).then_with(|| a.id.cmp(&b.id)));
            if *self.ordered != ordered {
                self.ordered = Arc::new(ordered);
            }
        }
        result.records = Arc::clone(&self.ordered);
        self.history.records.supported = records;
        if self.history_loaded {
            for (project, root) in &result.project_roots {
                if self.history.project_roots.get(project) != Some(root) {
                    self.history.project_roots.insert(project.clone(), root.clone());
                    self.history_dirty = true;
                }
            }
            if self.history_dirty {
                match write_json_atomic(&self.history_path, &self.history) {
                    Ok(()) => self.history_dirty = false,
                    Err(_) => {
                        result.history_error =
                            Some("历史保存失败，新增用量暂仅保留在内存；下次刷新会重试。".into())
                    }
                }
            }
        }
        if failures > 0 {
            result
                .warnings
                .push(format!("Codex：{failures} 处日志无法读取，统计可能不完整"));
        }
        if invalid > 0 {
            result
                .warnings
                .push(format!("Codex：{invalid} 条记录格式无效，已跳过"));
        }
        result
    }
    pub fn invalidate_service(&mut self, service: &str) -> Result<(), String> {
        match service {
            "codex" => self.cache.clear(),
            "antigravity" => self.antigravity.clear_cache(),
            _ => return Err("请选择要重新扫描的服务。".into()),
        }
        Ok(())
    }
    fn read_file(&mut self, path: &Path, history: &BTreeMap<String, Arc<UsageRecord>>) -> io::Result<Option<CachedFile>> {
        let metadata = fs::metadata(path)?;
        if !metadata.is_file() {
            return Err(io::Error::other("not regular file"));
        }
        let modified = metadata.modified()?;
        let identifier = file_id::get_file_id(path).ok();
        let previous = self.cache.get_mut(path);
        if previous.as_ref().is_some_and(|p| {
            p.identifier == identifier && p.size == metadata.len() && p.modified == modified
        }) {
            return Ok(None);
        }
        let appended = path.extension().is_some_and(|ext| ext == "jsonl")
            && identifier.is_some()
            && previous.as_ref().is_some_and(|p| {
                p.identifier == identifier && metadata.len() > p.size && modified >= p.modified
            });
        parse_file(
            path,
            metadata.len(),
            modified,
            identifier,
            if appended { previous } else { None },
            history,
        )
        .map(Some)
    }
}

fn collect_files(directory: &Path, files: &mut Vec<PathBuf>, failures: &mut usize) {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(_) => {
            *failures += 1;
            return;
        }
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                *failures += 1;
                continue;
            }
        };
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => collect_files(&entry.path(), files, failures),
            Ok(kind)
                if kind.is_file()
                    && (name.to_string_lossy().ends_with(".jsonl")
                        || name.to_string_lossy().ends_with(".jsonl.zst")) =>
            {
                files.push(entry.path())
            }
            Err(_) => *failures += 1,
            _ => {}
        }
    }
}

fn update_legacy_fork_replays(
    cache: &HashMap<PathBuf, CachedFile>,
    archive: &Path,
    known: &mut BTreeMap<String, Vec<f64>>,
) -> bool {
    let mut parents = HashMap::<&str, Vec<(&Path, &CachedFile)>>::new();
    for file in cache.values() {
        if let Some((id, _)) = &file.context.legacy_fork {
            parents.entry(id).or_default();
        }
    }
    if parents.is_empty() {
        return false;
    }
    for (path, file) in cache {
        if let Some(sources) = parents.get_mut(file.context.session.as_str()) {
            sources.push((path, file));
        }
    }
    let mut observations = BTreeMap::new();
    for child in cache.values() {
        let Some((id, fork_time)) = &child.context.legacy_fork else {
            continue;
        };
        let sources = &parents[id.as_str()];
        // 历史汇总没有原响应 ID。父源已移除时只沿用先前确认的结果。
        if sources.is_empty() || child.invalid_lines != 0 {
            continue;
        }
        // 普通 / 压缩副本只采信每份父日志都能确认的前缀。
        let prefix = sources
            .iter()
            .map(|(path, parent)| {
                replay_prefix(child, *fork_time, parent, path.starts_with(archive))
            })
            .min()
            .unwrap_or(0);
        let child_key = format!("codex:{}:", child.context.session);
        for (index, r) in child.records.iter().enumerate() {
            let row = &r.usage;
            if row.id.starts_with(&child_key) {
                let key = (row.id.as_str(), row.date.to_bits());
                // 同一行在任一子文件副本中属于自身用量时保留。
                *observations.entry(key).or_insert(true) &= index < prefix;
            }
        }
    }
    let mut changed = false;
    for ((id, stamp), replayed) in observations {
        let date = f64::from_bits(stamp);
        if replayed {
            let dates = known.entry(id.to_owned()).or_default();
            if !dates.contains(&date) {
                dates.push(date);
                changed = true;
            }
        } else if let Some(dates) = known.get_mut(id) {
            if let Some(index) = dates.iter().position(|value| *value == date) {
                dates.swap_remove(index);
                if dates.is_empty() {
                    known.remove(id);
                }
                changed = true;
            }
        }
    }
    changed
}

fn replay_prefix(child: &CachedFile, fork_time: f64, parent: &CachedFile, archived: bool) -> usize {
    fn signature(id: &str) -> Option<&str> {
        id.splitn(3, ':')
            .nth(2)
            .filter(|key| key.starts_with('{') || key.starts_with("usage:"))
    }
    if parent.invalid_lines != 0 {
        return 0;
    }
    let matching_prefix = |allow_rewritten_time| {
        child
            .records
            .iter()
            .zip(&parent.records)
            .take_while(|(entry, original)| {
                let record = &entry.usage;
                let parent = &original.usage;
                let Some(key) = signature(&record.id) else {
                    return false;
                };
                if signature(&parent.id) != Some(key)
                    || !record.tokens.same_counts(&parent.tokens)
                    || parent.date > fork_time
                {
                    return false;
                }
                if let Some((response, owner)) = &entry.request {
                    if owner.as_deref() == Some(child.context.session.as_str()) {
                        return false;
                    }
                    if let Some((parent_response, parent_owner)) = &original.request {
                        return response == parent_response
                            && (owner.is_none()
                                || parent_owner.is_none()
                                || owner == parent_owner);
                    }
                }
                // 活跃父日志只凭改写后的时间和相同计数，不能确认请求归属。
                allow_rewritten_time || key.starts_with("usage:") || record.date == parent.date
            })
            .count()
    };
    if archived && parent.complete_through.is_some_and(|last| last < fork_time) {
        let prefix = matching_prefix(true);
        let own = &child.records[prefix..];
        // 子日志可能刚写完一段与父日志相似的用量；等它出现明确分歧后再扣除。
        if prefix > 0 && !own.is_empty() && own.iter().all(|r| r.usage.date > fork_time) {
            let parent_keys: BTreeSet<_> = parent
                .records
                .iter()
                .filter_map(|r| signature(&r.usage.id))
                .collect();
            if own
                .iter()
                .all(|r| signature(&r.usage.id).is_some_and(|key| !parent_keys.contains(key)))
            {
                return prefix;
            }
        }
    }
    matching_prefix(false)
}

fn merge_record(records: &mut BTreeMap<String, Arc<UsageRecord>>, parsed: &CodexLogRecord) -> bool {
    let record = &parsed.usage;
    if let Some(old) = records.get_mut(&record.id) {
        if Arc::ptr_eq(old, record) || record.date > old.date {
            return false;
        }
        if record.date == old.date {
            if !old.tokens.same_counts(&record.tokens) {
                return false;
            }
            let mut changed = false;
            if parsed.model_from_event && old.model != record.model {
                Arc::make_mut(old).model.clone_from(&record.model);
                changed = true;
            }
            if old.estimated_duration.is_none() && record.estimated_duration.is_some() {
                Arc::make_mut(old).estimated_duration = record.estimated_duration;
                changed = true;
            }
            if old.estimated_first_token.is_none() && record.estimated_first_token.is_some() {
                Arc::make_mut(old).estimated_first_token = record.estimated_first_token;
                changed = true;
            }
            if old.service_tier_reported.is_none() && record.service_tier_reported.is_some() {
                Arc::make_mut(old).service_tier_reported = record.service_tier_reported;
                changed = true;
            }
            if old.tokens.cache_write_reported.is_none() && record.tokens.cache_write_reported.is_some() {
                Arc::make_mut(old).tokens.cache_write_reported = record.tokens.cache_write_reported;
                changed = true;
            }
            return changed;
        }
    }
    records.insert(record.id.clone(), record.clone());
    true
}

pub(crate) fn is_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(i, byte)| {
            if [8, 13, 18, 23].contains(&i) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

fn parse_file(
    path: &Path,
    size: u64,
    modified: SystemTime,
    identifier: Option<file_id::FileId>,
    previous: Option<&mut CachedFile>,
    history: &BTreeMap<String, Arc<UsageRecord>>,
) -> io::Result<CachedFile> {
    let compressed = path.extension().is_some_and(|ext| ext == "zst");
    let filename = path.file_name().unwrap_or_default().to_string_lossy();
    let filename = filename.strip_suffix(".zst").unwrap_or(&filename);
    let filename = filename.strip_suffix(".jsonl").unwrap_or(filename);
    let filename_id = filename
        .get(filename.len().saturating_sub(36)..)
        .unwrap_or(filename);
    let valid_uuid = is_uuid(filename_id);
    let session = if valid_uuid { filename_id } else { filename }.to_owned();
    let mut context = previous.as_ref()
        .map(|p| p.context.clone())
        .unwrap_or_else(|| ParseContext {
            emitter: session.clone(),
            session,
            local_thread: None,
            continuation: None,
            thread_parent: None,
            legacy_fork: None,
            latest_event: None,
            project: String::new(),
            model: "未知模型".into(),
            saw_meta: false,
            service_tier: "standard".into(),
            service_tier_reported: false,
            timer: RequestTimer::default(),
            previous_signature: None,
            line_number: 0,
        });
    let mut records = Vec::new();
    let mut invalid = previous.as_ref().map_or(0, |p| p.complete_invalid_lines);
    let mut offset = previous.as_ref().map_or(0, |p| p.offset);
    let mut file = File::open(path)?;
    let input: Box<dyn Read> = if compressed {
        // 默认读取全部拼接帧；解码器的 EOF 校验保留截断/损坏错误。
        Box::new(zstd::stream::read::Decoder::new(file)?)
    } else {
        file.seek(SeekFrom::Start(offset))?;
        Box::new(file.take(size.saturating_sub(offset)))
    };
    let mut reader = BufReader::with_capacity(256 * 1024, input);
    let mut line = Vec::new();
    let mut pending = Vec::new();
    loop {
        line.clear();
        let count = reader.read_until(b'\n', &mut line)?;
        if count == 0 {
            break;
        }
        if line.last() == Some(&b'\n') {
            offset += count as u64;
            line.pop();
            context.consume(
                &line,
                filename,
                filename_id,
                valid_uuid,
                &mut records,
                &mut invalid,
            );
        } else {
            pending = line;
            break;
        }
    }
    let checkpoint = context.clone();
    let complete_record_count = previous.as_ref().map_or(0, |p| p.complete_record_count) + records.len();
    let complete_invalid_lines = invalid;
    // 无换行但完整的 JSON 参与展示；续读回到末行起点恢复上下文。
    let complete_tail = pending.is_empty() || serde_json::from_slice::<Value>(&pending).is_ok();
    if !pending.is_empty() && (compressed || complete_tail) {
        context.consume(
            &pending,
            filename,
            filename_id,
            valid_uuid,
            &mut records,
            &mut invalid,
        );
    }
    for parsed in &mut records {
        if let Some(saved) = history.get(&parsed.usage.id).filter(|saved| *saved == &parsed.usage) {
            parsed.usage = Arc::clone(saved);
        }
    }
    // 读完再转移旧前缀，I/O 失败时保留上次完整的缓存和断点。
    if let Some(previous) = previous {
        let mut prefix = std::mem::take(&mut previous.records);
        prefix.truncate(previous.complete_record_count);
        prefix.append(&mut records);
        records = prefix;
    }
    Ok(CachedFile {
        size,
        modified,
        identifier,
        records,
        invalid_lines: invalid,
        complete_through: context.latest_event.filter(|_| complete_tail),
        continuation: context.continuation,
        thread_parent: context.thread_parent,
        offset,
        complete_record_count,
        complete_invalid_lines,
        context: checkpoint,
    })
}

impl ParseContext {
    fn consume(
        &mut self,
        line: &[u8],
        filename: &str,
        filename_id: &str,
        valid_uuid: bool,
        records: &mut Vec<CodexLogRecord>,
        invalid: &mut usize,
    ) {
        self.line_number += 1;
        if line.is_empty() {
            return;
        }
        let row: Map<String, Value> = match serde_json::from_slice(line) {
            Ok(row) => row,
            Err(_) => {
                *invalid += 1;
                return;
            }
        };
        let kind = row.get("type").and_then(Value::as_str).unwrap_or("");
        let empty = Map::new();
        let payload = row
            .get("payload")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        let date = row
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(parse_timestamp);
        if let Some(date) = date {
            self.latest_event = Some(self.latest_event.unwrap_or(date).max(date));
        }
        if kind == "session_meta" {
            if let Some(id) = payload
                .get("id")
                .and_then(Value::as_str)
                .or_else(|| payload.get("session_id").and_then(Value::as_str))
            {
                self.emitter = id.into();
            }
            if !self.saw_meta {
                self.project = payload
                    .get("cwd")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .into();
                if !valid_uuid {
                    self.session = self.emitter.clone();
                }
                if self.session == self.emitter
                    && !payload.contains_key("history_base")
                    && !payload.contains_key("forked_from_ordinal_exclusive")
                    && !row.contains_key("ordinal")
                {
                    self.legacy_fork = payload.get("forked_from_id")
                        .and_then(Value::as_str)
                        .filter(|parent| is_uuid(parent) && *parent != self.session)
                        .zip(date)
                        .map(|(parent, date)| (parent.to_owned(), date));
                }
                let prefix = filename
                    .get(..filename.len().saturating_sub(37))
                    .unwrap_or("");
                let thread = prefix.get(prefix.len().saturating_sub(36)..).unwrap_or("");
                if filename.as_bytes().get(filename.len().saturating_sub(37)) == Some(&b'_')
                    && valid_uuid
                    && is_uuid(thread)
                    && thread == self.emitter
                {
                    self.continuation = Some((filename_id.into(), thread.into()));
                }
                // session_id may be shared across a family; only the header's own id identifies the child.
                let thread = self.continuation.as_ref().map_or(self.session.as_str(), |(_, thread)| thread);
                if payload.get("id").and_then(Value::as_str) == Some(thread) && !thread.is_empty() {
                    if is_uuid(thread) && payload.get("source").and_then(|source| source.get("subagent")).is_none() {
                        self.local_thread = Some(thread.to_owned());
                    }
                    self.thread_parent = payload.get("source")
                        .and_then(|source| source.pointer("/subagent/thread_spawn/parent_thread_id"))
                        .and_then(Value::as_str)
                        .filter(|parent| !parent.trim().is_empty() && *parent != thread)
                        .map(|parent| (thread.to_owned(), parent.to_owned()));
                }
                self.saw_meta = true;
            }
            return;
        }
        if kind == "turn_context" {
            if let Some(model) = payload.get("model").and_then(Value::as_str) {
                self.model = model.into();
            }
            if let Some(tier) = payload.get("service_tier").and_then(Value::as_str) {
                self.service_tier = tier.into();
                self.service_tier_reported = true;
            }
            if let Some(date) = date {
                self.timer.boundary = Some(self.timer.boundary.unwrap_or(date).max(date));
            }
            return;
        }
        let event = payload.get("type").and_then(Value::as_str).unwrap_or("");
        if kind == "event_msg" && event == "thread_settings_applied" {
            let settings = payload
                .get("thread_settings")
                .and_then(Value::as_object)
                .unwrap_or(payload);
            if let Some(model) = settings.get("model").and_then(Value::as_str) {
                self.model = model.into();
            }
            let tier = settings.get("service_tier").and_then(Value::as_str);
            self.service_tier = tier.unwrap_or("unknown").into();
            self.service_tier_reported = tier.is_some();
            return;
        }
        if kind == "token_usage_record" {
            self.timer.usage_record = date.and_then(|date| ResponseUsage::parse(date, payload));
            return;
        }
        if let Some(date) = date {
            if kind == "response_item" {
                if event == "message"
                    && payload.get("role").and_then(Value::as_str) != Some("assistant")
                {
                    self.timer.boundary = Some(self.timer.boundary.unwrap_or(date).max(date));
                } else if event.ends_with("_output") {
                    self.timer.boundary = Some(self.timer.boundary.unwrap_or(date).max(date));
                    if self.timer.last_output.is_some() {
                        self.timer.tool_output_after_model = Some(date);
                    }
                } else if event == "message" || event == "reasoning" || event.ends_with("_call") {
                    self.timer.observe_output(date, event.ends_with("_call"));
                }
            } else if kind == "event_msg" {
                match event {
                    "task_started" | "turn_aborted" => self.timer.reset(Some(date)),
                    "item_completed" => {
                        let item = payload
                            .get("item")
                            .and_then(|v| v.get("type"))
                            .and_then(Value::as_str);
                        if matches!(item, Some("Reasoning" | "AgentMessage")) {
                            if let Some(stamp) = payload
                                .get("started_at_ms")
                                .and_then(Value::as_f64)
                                .filter(|v| *v > 0.0 && *v <= date * 1000.0)
                            {
                                let started = stamp / 1000.0;
                                self.timer.first_output =
                                    Some(self.timer.first_output.unwrap_or(started).min(started));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if kind != "event_msg" || event != "token_count" {
            return;
        }
        let response = self.timer.usage_record.take();
        let Some(info) = payload.get("info").and_then(Value::as_object) else {
            return;
        };
        let Some(usage) = info.get("last_token_usage").and_then(Value::as_object) else {
            return;
        };
        let signature = info
            .get("total_token_usage")
            .filter(|v| v.is_object())
            .map(canonical_signature);
        let duplicate = signature.is_some() && signature == self.previous_signature;
        self.previous_signature = signature.clone();
        let Some(tokens) = token_counts(usage) else {
            *invalid += 1;
            return;
        };
        let compacted = tokens.total() == 0;
        let request = response
            .as_ref()
            .filter(|r| compacted || r.tokens.same_counts(&tokens))
            .and_then(|r| r.response_id.clone().map(|id| (id, r.owner.clone())));
        let (signature, date, tokens, event_model, timing) = if compacted {
            // 远程压缩会保留累计数，并把本次 token_count 的用量清零。
            if !duplicate || response.is_some() {
                self.timer.finish(date, &tokens, None);
            }
            if ["total_tokens", "reasoning_output_tokens"]
                .iter()
                .any(|field| usage.get(*field).is_some_and(|value| value.as_u64() != Some(0)))
            {
                return;
            }
            let Some(response) = response.filter(|r| r.tokens.total() > 0) else {
                return;
            };
            let Some(response_id) = response.response_id else {
                return;
            };
            (
                format!("usage:{response_id}"),
                response.date,
                response.tokens,
                response.model,
                None,
            )
        } else {
            if duplicate {
                return;
            }
            let timing = self.timer.finish(date, &tokens, response.as_ref());
            let Some(date) = date else {
                *invalid += 1;
                return;
            };
            let signature =
                signature.unwrap_or_else(|| format!("{}:{}", self.session, self.line_number));
            let model = [info.get("model"), info.get("model_name"), payload.get("model")]
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::trim)
                .find(|model| !model.is_empty())
                .map(str::to_owned);
            (signature, date, tokens, model, timing)
        };
        let model_from_event = event_model.is_some();
        let usage = UsageRecord {
            id: format!("codex:{}:{signature}", self.emitter),
            service: "codex".into(),
            session: self.session.clone(),
            project: self.project.clone(),
            model: event_model.unwrap_or_else(|| self.model.clone()),
            date,
            tokens,
            service_tier: self.service_tier.to_lowercase(),
            is_us_only: false,
            service_tier_reported: Some(self.service_tier_reported),
            estimated_duration: timing.map(|value| value.0),
            estimated_first_token: timing.and_then(|value| value.1),
        };
        records.push(CodexLogRecord {
            usage: Arc::new(usage),
            model_from_event,
            request,
        });
    }
}

fn canonical_signature(value: &Value) -> String {
    fn sorted(value: &Value) -> Value {
        match value {
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(key, value)| (key.clone(), sorted(value)))
                    .collect::<BTreeMap<_, _>>()
                    .into_iter()
                    .collect(),
            ),
            Value::Array(values) => Value::Array(values.iter().map(sorted).collect()),
            _ => value.clone(),
        }
    }
    serde_json::to_string(&sorted(value)).expect("JSON signature")
}

fn token_counts(values: &Map<String, Value>) -> Option<UsageTokens> {
    let count = |value: Option<&Value>| {
        value
            .and_then(|v| {
                v.as_u64().or_else(|| {
                    v.as_f64()
                        .filter(|n| *n >= 0.0 && n.fract() == 0.0 && *n < (i64::MAX / 16) as f64)
                        .map(|n| n as u64)
                })
            })
            .filter(|n| *n < i64::MAX as u64 / 16)
    };
    let input = count(values.get("input_tokens"))?;
    let output = count(values.get("output_tokens"))?;
    let details = values.get("input_tokens_details");
    let cached = count(values.get("cached_input_tokens"))
        .or_else(|| count(values.get("cache_read_input_tokens")))
        .or_else(|| count(details.and_then(|v| v.get("cached_tokens"))))
        .unwrap_or(0);
    let mut write = count(values.get("cache_write_input_tokens"))
        .or_else(|| count(values.get("cache_write_tokens")))
        .or_else(|| count(details.and_then(|v| v.get("cache_write_tokens"))));
    let mut cache_write_long = 0;
    if let Some(ttl) = details.and_then(|v| v.get("cache_write_tokens_details")) {
        let short = count(ttl.get("ttl_30m_tokens"))?;
        cache_write_long = count(ttl.get("ttl_12h_tokens"))?;
        let total = short + cache_write_long;
        if write.is_some_and(|count| count != total) { return None; }
        write = Some(total);
    }
    let cache_write = write.unwrap_or(0);
    if cached + cache_write > input {
        return None;
    }
    Some(UsageTokens {
        input: input - cached - cache_write,
        output,
        cached,
        cache_write,
        cache_write_long,
        cache_write_reported: Some(write.is_some()),
        ..Default::default()
    })
}

#[derive(Clone)]
struct ResponseUsage {
    date: f64,
    tokens: UsageTokens,
    response_id: Option<String>,
    owner: Option<String>,
    model: Option<String>,
}

impl ResponseUsage {
    fn parse(date: f64, payload: &Map<String, Value>) -> Option<Self> {
        let text = |key: &str| payload.get(key)?.as_str().map(str::trim).filter(|s| !s.is_empty());
        let owner = text("thread_id").filter(|id| {
            payload.get("session_id").is_none_or(|session| session.as_str() == Some(*id))
        });
        Some(Self {
            date,
            tokens: token_counts(payload.get("usage")?.as_object()?)?,
            response_id: text("response_id").map(str::to_owned),
            owner: owner.map(str::to_owned),
            model: text("model").map(str::to_owned),
        })
    }
}

// Timing boundaries adapted from farion1231/cc-switch (MIT).
// Copyright (c) 2025 Jason Young. See Resources/ThirdPartyNotices/cc-switch-LICENSE.txt.
#[derive(Clone, Default)]
struct RequestTimer {
    boundary: Option<f64>,
    last_token_count: Option<f64>,
    start: Option<f64>,
    last_output: Option<f64>,
    tool_output_after_model: Option<f64>,
    usage_record: Option<ResponseUsage>,
    first_output: Option<f64>,
    starts_with_tool_call: bool,
}

impl RequestTimer {
    fn observe_output(&mut self, date: f64, is_tool_call: bool) {
        if self.start.is_none() && self.last_token_count.is_some_and(|last| date - last <= 0.1) {
            return;
        }
        if self.last_output.is_none() {
            self.start = self.boundary;
            self.starts_with_tool_call = is_tool_call;
        }
        self.last_output = Some(date);
        self.tool_output_after_model = None;
    }
    fn reset(&mut self, date: Option<f64>) {
        *self = Self {
            boundary: self.boundary.into_iter().chain(date).max_by(f64::total_cmp),
            last_token_count: self.last_token_count,
            ..Self::default()
        };
    }
    fn finish(
        &mut self,
        date: Option<f64>,
        tokens: &UsageTokens,
        response: Option<&ResponseUsage>,
    ) -> Option<(f64, Option<f64>)> {
        let timing = self.start.or(self.boundary).and_then(|start| {
            let end = if let Some(response) = response {
                let record = &response.tokens;
                if record.input + record.cache_write == tokens.input + tokens.cache_write
                    && record.cached == tokens.cached
                    && record.output == tokens.output
                {
                    Some(response.date)
                } else if self
                    .tool_output_after_model
                    .is_some_and(|tool| date.is_none_or(|stamp| stamp - tool <= 0.1))
                {
                    self.last_output
                } else {
                    date
                }
            } else if self
                .tool_output_after_model
                .is_some_and(|tool| date.is_none_or(|stamp| stamp - tool <= 0.1))
            {
                self.last_output
            } else {
                date
            }?;
            let duration = end - start;
            if duration <= 0.0 || duration > 3600.0 {
                return None;
            }
            let first_token = if self.starts_with_tool_call {
                None
            } else {
                self.first_output
                    .map(|first| first - start)
                    .filter(|first| *first > 0.0 && *first <= duration)
            };
            Some((duration, first_token))
        });
        self.reset(date);
        self.last_token_count = date;
        timing
    }
}
