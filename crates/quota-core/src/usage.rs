// Log formats and deduplication adapted from nanvon/cc-bar (MIT).
// Copyright (c) 2026 nanvon. See Resources/ThirdPartyNotices/cc-bar-LICENSE.txt.
use crate::{
    parse_timestamp, project::main_project_path,
    usage_db::{db_error, get_record, put_record},
    ModelPricing,
};
use rusqlite::{params, Connection};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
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
    pub reasoning_effort: Option<String>,
    pub service_tier: String,
    #[serde(rename = "isUSOnly")]
    pub is_us_only: bool,
    pub service_tier_reported: Option<bool>,
    pub estimated_duration: Option<f64>,
    pub estimated_first_token: Option<f64>,
}

impl UsageRecord {
    pub fn estimated_output_tokens_per_second(&self) -> Option<f64> {
        output_speed(
            &self.service,
            (self.tokens.output_reported != Some(false)).then_some(self.tokens.output),
            self.estimated_duration,
            self.estimated_first_token,
            None,
        )
    }
}

pub(crate) fn output_speed(
    service: &str,
    output: Option<u64>,
    duration: Option<f64>,
    first: Option<f64>,
    after_first: Option<bool>,
) -> Option<f64> {
    let output = output?;
    // Antigravity 的输出包含隐藏思考，思考耗时计入了首字等待。
    let seconds = match after_first {
        Some(true) if service == "antigravity" => return None,
        Some(false) => duration?,
        None if service == "antigravity" => duration?,
        _ => duration? - first?,
    };
    (output > 0 && seconds >= 1.0 && output as f64 <= 10_000.0 * seconds)
        .then(|| output as f64 / seconds)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageScan {
    pub changed: bool,
    #[serde(default)]
    pub codex_thread_parents: BTreeMap<String, String>,
    #[serde(default)]
    pub local_codex_threads: BTreeSet<String>,
    pub project_roots: BTreeMap<String, String>,
    pub warnings: Vec<String>,
    pub file_count: usize,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AntigravityImportResult {
    pub imported_records: usize,
    pub skipped_sessions: Vec<String>,
    pub warnings: Vec<String>,
}

type Prices = BTreeMap<String, ModelPricing>;

pub(super) fn load_sources<T: DeserializeOwned>(
    db: &Connection,
    service: &str,
) -> rusqlite::Result<BTreeMap<String, T>> {
    let mut statement = db.prepare_cached("SELECT path, state FROM scan_sources WHERE service=?1")?;
    let mut rows = statement.query([service])?;
    let mut sources = BTreeMap::new();
    while let Some(row) = rows.next()? {
        // 断点可由源日志重建。解析上下文升级后，无法复用的文件从头扫描。
        if let Ok(state) = serde_json::from_str(row.get_ref(1)?.as_str()?) {
            sources.insert(row.get(0)?, state);
        }
    }
    Ok(sources)
}

pub(super) fn encode_state(state: &impl Serialize) -> rusqlite::Result<String> {
    serde_json::to_string(state).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))
}

pub(super) fn save_source(db: &Connection, service: &str, path: &str, json: &str) -> rusqlite::Result<()> {
    db.prepare_cached("INSERT OR REPLACE INTO scan_sources(service,path,state) VALUES(?1,?2,?3)")?
        .execute([service, path, json])?;
    Ok(())
}

pub(super) fn remove_sources<'a>(
    db: &mut Connection,
    service: &str,
    paths: impl ExactSizeIterator<Item = &'a String>,
) -> rusqlite::Result<()> {
    if paths.len() == 0 {
        return Ok(());
    }
    let tx = db.transaction()?;
    for path in paths {
        tx.prepare_cached("DELETE FROM scan_sources WHERE service=?1 AND path=?2")?
            .execute([service, path])?;
    }
    tx.commit()
}

struct CodexLogRecord {
    usage: UsageRecord,
    model_from_event: bool,
    discard_timing: bool,
    request: Option<(String, Option<String>)>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Stamp {
    size: u64,
    pub(super) modified: SystemTime,
    identifier: Option<file_id::FileId>,
}

impl Stamp {
    pub fn optional(path: &Path) -> io::Result<Option<Self>> {
        match Self::read(path) {
            Ok(stamp) => Ok(Some(stamp)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub(super) fn read(path: &Path) -> io::Result<Self> {
        let metadata = fs::metadata(path)?;
        if !metadata.is_file() {
            return Err(io::Error::other("not regular file"));
        }
        #[cfg(unix)]
        let identifier = {
            use std::os::unix::fs::MetadataExt;
            Some(file_id::FileId::new_inode(metadata.dev(), metadata.ino()))
        };
        #[cfg(not(unix))]
        let identifier = file_id::get_file_id(path).ok();
        Ok(Self {
            size: metadata.len(),
            modified: metadata.modified()?,
            identifier,
        })
    }
}

#[derive(Serialize, Deserialize)]
struct FileState {
    stamp: Stamp,
    invalid_lines: usize,
    continuation: Option<(String, String)>,
    thread_parent: Option<(String, String)>,
    offset: u64,
    complete_invalid_lines: usize,
    context: ParseContext,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    fork_inputs: Vec<(PathBuf, Stamp)>,
}

struct ParsedFile {
    state: FileState,
    complete_through: Option<f64>,
    records: Vec<CodexLogRecord>,
}

#[derive(Clone, Serialize, Deserialize)]
struct ParseContext {
    session: String,
    local_thread: Option<String>,
    continuation: Option<(String, String)>,
    thread_parent: Option<(String, String)>,
    legacy_fork: Option<(String, u64)>,
    #[serde(with = "clock_bits")]
    latest_event: Option<f64>,
    emitter: String,
    project: String,
    model: String,
    saw_meta: bool,
    reasoning_effort: Option<String>,
    service_tier: String,
    service_tier_reported: bool,
    timer: RequestTimer,
    previous_signature: Option<String>,
    line_number: usize,
}

#[derive(Default)]
struct CodexBatch {
    records: Vec<CodexLogRecord>,
    cursors: Vec<(String, String)>,
}

impl CodexBatch {
    fn commit(&mut self, db: &mut Connection, prices: &Prices) -> rusqlite::Result<bool> {
        if self.cursors.is_empty() {
            return Ok(false);
        }
        let tx = db.transaction()?;
        let mut changed = false;
        for record in self.records.drain(..) {
            changed |= merge_record(&tx, prices, record)?;
        }
        for (path, state) in self.cursors.drain(..) {
            save_source(&tx, "codex", &path, &state)?;
        }
        tx.commit()?;
        Ok(changed)
    }
}

pub struct LocalUsageReader {
    codex_home: PathBuf,
    codex_sources: Option<BTreeMap<String, FileState>>,
    projects: Option<Vec<(String, Option<String>)>>,
    antigravity: crate::antigravity_usage::AntigravityUsageReader,
    changed: bool,
}

impl LocalUsageReader {
    pub fn with_t3_home(codex_home: PathBuf, gemini_home: PathBuf, t3_home: Option<PathBuf>) -> Self {
        Self {
            codex_home,
            codex_sources: None,
            projects: None,
            antigravity: crate::antigravity_usage::AntigravityUsageReader::new(gemini_home, t3_home),
            changed: false,
        }
    }

    pub fn clear_history(&mut self, db: &mut Connection, service: &str) -> Result<(), String> {
        let clear_state = match service {
            "codex" => "DELETE FROM codex_fork_replays",
            "antigravity" => {
                "DELETE FROM antigravity_import_times;
                 DELETE FROM legacy_metadata WHERE key='antigravityModified'"
            }
            _ => return Err("请选择要清除历史的服务。".into()),
        };
        let tx = db.transaction().map_err(db_error)?;
        let deleted = tx
            .execute("DELETE FROM usage_records WHERE service=?1", [service])
            .map_err(db_error)?;
        tx.execute("DELETE FROM legacy_records WHERE service=?1", [service])
            .map_err(db_error)?;
        tx.execute("DELETE FROM scan_sources WHERE service=?1", [service])
            .map_err(db_error)?;
        tx.execute_batch(clear_state).map_err(db_error)?;
        crate::usage_db::prune_projects(&tx).map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        if service == "codex" {
            self.codex_sources = None;
        }
        self.changed |= deleted != 0;
        Ok(())
    }

    pub fn invalidate_service(&mut self, db: &mut Connection, service: &str) -> Result<(), String> {
        if !matches!(service, "codex" | "antigravity") {
            return Err("请选择要重新扫描的服务。".into());
        }
        db.execute("DELETE FROM scan_sources WHERE service=?1", [service])
            .map_err(db_error)?;
        if service == "codex" {
            self.codex_sources = None;
        }
        Ok(())
    }

    pub fn import_antigravity(
        &mut self,
        db: &mut Connection,
        prices: &Prices,
        root: &Path,
    ) -> Result<AntigravityImportResult, String> {
        let imported = self.antigravity.import(db, prices, root)?;
        self.changed |= imported.imported_records != 0;
        Ok(imported)
    }

    pub fn scan(&mut self, db: &mut Connection, prices: &Prices, rescan: bool) -> Result<UsageScan, String> {
        if rescan {
            db.execute("DELETE FROM scan_sources", []).map_err(db_error)?;
            self.codex_sources = None;
        }
        let mut result = UsageScan { changed: self.changed, ..Default::default() };
        let scan = self
            .scan_codex(db, prices, &mut result)
            .and_then(|_| self.antigravity.scan(db, prices, &mut result))
            .and_then(|_| update_projects(db, &mut result, &mut self.projects));
        // 前面批次可能已经提交，重试成功时仍要通知界面。
        self.changed = result.changed && scan.is_err();
        scan.map_err(db_error)?;
        Ok(result)
    }

    fn scan_codex(
        &mut self,
        db: &mut Connection,
        prices: &Prices,
        result: &mut UsageScan,
    ) -> rusqlite::Result<()> {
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
        files.sort_by(|a, b| a.file_name().cmp(&b.file_name()).then_with(|| a.cmp(b)));
        let sessions = self.codex_home.join("sessions");
        // 只复用上次完整扫描的断点。中途失败时下轮从已提交的批次继续。
        let mut previous = match self.codex_sources.take() {
            Some(sources) => sources,
            None => load_sources::<FileState>(db, "codex")?,
        };
        let mut sources = BTreeMap::<String, Vec<(PathBuf, FileState)>>::new();
        let mut changed_sessions = BTreeSet::new();
        let mut unreadable = BTreeSet::new();
        let mut continuations = BTreeMap::new();
        let mut invalid = 0;
        let mut batch = CodexBatch::default();
        for path in files {
            let key = path.to_string_lossy();
            let old = previous.remove(key.as_ref());
            let read = read_file(&path, old.as_ref(), &changed_sessions);
            let state = match read {
                Ok(Some(file)) => {
                    let state = file.state;
                    changed_sessions.insert(state.context.session.clone());
                    if state.context.legacy_fork.is_none() {
                        batch.records.extend(file.records);
                        batch.cursors.push((key.into_owned(), encode_state(&state)?));
                        // 文件和断点一起提交。空日志较多时也限制单批的断点数量。
                        if batch.records.len() >= 1_000 || batch.cursors.len() >= 128 {
                            result.changed |= batch.commit(db, prices)?;
                        }
                    }
                    result.file_count += 1;
                    state
                }
                Ok(None) => {
                    result.file_count += 1;
                    old.unwrap()
                }
                Err(_) => {
                    failures += 1;
                    let Some(mut state) = old else { continue };
                    unreadable.insert(path.clone());
                    state.context.local_thread = None;
                    state
                }
            };
            if path.starts_with(&sessions) {
                if let Some(thread) = &state.context.local_thread {
                    result.local_codex_threads.insert(thread.clone());
                }
            }
            invalid += state.invalid_lines;
            if let Some((segment, thread)) = &state.continuation {
                continuations.insert(segment.clone(), thread.clone());
            }
            if let Some((child, parent)) = &state.thread_parent {
                result.codex_thread_parents.insert(child.clone(), parent.clone());
            }
            sources
                .entry(state.context.session.clone())
                .or_default()
                .push((path, state));
        }
        result.changed |= batch.commit(db, prices)?;
        remove_sources(db, "codex", previous.keys())?;
        let archive = self.codex_home.join("archived_sessions");
        let mut refreshed_fork = false;
        for children in sources.values() {
            let parents: BTreeSet<_> = children
                .iter()
                .filter_map(|(_, state)| state.context.legacy_fork.as_ref().map(|(id, _)| id))
                .collect();
            if parents.is_empty() {
                continue;
            }
            let family: Vec<_> = children
                .iter()
                .chain(parents.into_iter().filter_map(|id| sources.get(id)).flatten())
                .collect();
            let inputs: Vec<_> = family
                .iter()
                .map(|(p, state)| (p.clone(), state.stamp.clone()))
                .collect();
            if children
                .iter()
                .all(|(_, state)| state.context.legacy_fork.is_none() || state.fork_inputs == inputs)
            {
                continue;
            }
            refreshed_fork = true;
            let mut files = Vec::with_capacity(family.len());
            let mut readable_children = 0;
            for (index, (path, state)) in family.iter().enumerate() {
                if unreadable.contains(path) {
                    continue;
                }
                match parse_file(path, state.stamp.clone(), None) {
                    Ok(file) => {
                        readable_children += usize::from(index < children.len());
                        files.push((path.as_path(), file));
                    }
                    Err(_) => {
                        unreadable.insert(path.clone());
                        failures += 1;
                    }
                }
            }
            if files.len() != family.len() || files.iter().any(|(_, file)| file.state.invalid_lines > 0) {
                // 证据不全时只沿用已确认的重放记录，保留断点供恢复后重新核对。
                let tx = db.transaction()?;
                for (_, child) in files.into_iter().take(readable_children) {
                    for record in child.records {
                        result.changed |= merge_record(&tx, prices, record)?;
                    }
                }
                tx.commit()?;
                continue;
            }
            result.changed |= reconcile_fork(db, prices, files, children.len(), &archive, inputs)?;
        }
        if !continuations.is_empty() {
            let tx = db.transaction()?;
            for (segment, thread) in continuations {
                result.changed |= tx.prepare_cached(
                    "UPDATE usage_records SET session=?1 WHERE service='codex' AND session=?2 AND session<>?1",
                )?.execute([thread, segment])? > 0;
            }
            tx.commit()?;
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
        // 分支重新核对后使用二次解析的断点，不能缓存首次读取的状态。
        if failures == 0 && !refreshed_fork {
            self.codex_sources = Some(
                sources
                    .into_values()
                    .flatten()
                    .map(|(path, state)| (path.to_string_lossy().into_owned(), state))
                    .collect(),
            );
        }
        Ok(())
    }
}

fn read_file(
    path: &Path,
    old: Option<&FileState>,
    changed: &BTreeSet<String>,
) -> io::Result<Option<ParsedFile>> {
    let stamp = Stamp::read(path)?;
    let previous = old.filter(|state| !changed.contains(&state.context.session));
    if previous.is_some_and(|state| state.stamp == stamp) {
        return Ok(None);
    }
    let appended = previous.filter(|state| {
        path.extension().is_some_and(|ext| ext == "jsonl")
            && stamp.identifier.is_some()
            && state.stamp.identifier == stamp.identifier
            && stamp.size > state.stamp.size
            && stamp.modified >= state.stamp.modified
    });
    parse_file(path, stamp, appended).map(Some)
}

fn update_projects(
    db: &mut Connection,
    result: &mut UsageScan,
    cache: &mut Option<Vec<(String, Option<String>)>>,
) -> rusqlite::Result<()> {
    // 即使用量没变，工作树的归属也可能改变。只复用项目清单，仍核对本机目录。
    let mut projects = match cache.take() {
        Some(projects) if !result.changed => projects,
        _ => db.prepare(
            "SELECT u.project, p.root FROM (SELECT DISTINCT project FROM usage_records) u
             LEFT JOIN project_roots p ON p.project=u.project",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?,
    };
    let mut updates = Vec::new();
    for (project, saved) in &mut projects {
        if let Some(root) = main_project_path(project) {
            if saved.as_ref() != Some(&root) {
                updates.push((project.clone(), root.clone()));
                *saved = Some(root);
            }
        }
        if let Some(root) = saved {
            result.project_roots.insert(project.clone(), root.clone());
        }
    }
    if !updates.is_empty() {
        let tx = db.transaction()?;
        for (project, root) in updates {
            tx.prepare_cached("INSERT OR REPLACE INTO project_roots(project,root) VALUES(?1,?2)")?
                .execute([project, root])?;
        }
        tx.commit()?;
        result.changed = true;
    }
    *cache = Some(projects);
    Ok(())
}

pub(crate) fn collect_files(directory: &Path, files: &mut Vec<PathBuf>, failures: &mut usize) {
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

// 只有旧版 fork 需要逐副本核对原始请求和前缀。父源或任一子副本变化时才重新核对。
fn reconcile_fork(
    db: &mut Connection,
    prices: &Prices,
    files: Vec<(&Path, ParsedFile)>,
    child_count: usize,
    archive: &Path,
    inputs: Vec<(PathBuf, Stamp)>,
) -> rusqlite::Result<bool> {
    let (children, parents) = files.split_at(child_count);
    let mut observations = BTreeMap::new();
    for (_, child) in children {
        let Some((id, fork_time)) = &child.state.context.legacy_fork else {
            continue;
        };
        let prefix = parents
            .iter()
            .filter(|(_, parent)| parent.state.context.session == *id)
            .map(|(path, parent)| {
                replay_prefix(
                    child,
                    f64::from_bits(*fork_time),
                    parent,
                    path.starts_with(archive),
                )
            })
            .min();
        // 父源已移除时沿用先前确认的重放记录。
        let Some(prefix) = prefix else { continue };
        let child_key = format!("codex:{}:", child.state.context.session);
        for (index, entry) in child.records.iter().enumerate() {
            let row = &entry.usage;
            if row.id.starts_with(&child_key) {
                *observations.entry((&row.id, row.date.to_bits())).or_insert(true) &= index < prefix;
            }
        }
    }
    let tx = db.transaction()?;
    let mut changed = false;
    for ((id, stamp), replayed) in observations {
        let date = f64::from_bits(stamp);
        if replayed {
            tx.prepare_cached("INSERT OR IGNORE INTO codex_fork_replays(id,date) VALUES(?1,?2)")?
                .execute(params![id, date])?;
            changed |= tx
                .prepare_cached("DELETE FROM usage_records WHERE id=?1 AND date=?2")?
                .execute(params![id, date])?
                != 0;
        } else {
            tx.prepare_cached("DELETE FROM codex_fork_replays WHERE id=?1 AND date=?2")?
                .execute(params![id, date])?;
        }
    }
    for (path, mut child) in files.into_iter().take(child_count) {
        for record in child.records {
            changed |= merge_record(&tx, prices, record)?;
        }
        if child.state.context.legacy_fork.is_some() {
            child.state.fork_inputs.clone_from(&inputs);
            save_source(
                &tx,
                "codex",
                &path.to_string_lossy(),
                &encode_state(&child.state)?,
            )?;
        }
    }
    tx.commit()?;
    Ok(changed)
}

fn replay_prefix(child: &ParsedFile, fork_time: f64, parent: &ParsedFile, archived: bool) -> usize {
    fn signature(id: &str) -> Option<&str> {
        id.splitn(3, ':')
            .nth(2)
            .filter(|key| key.starts_with('{') || key.starts_with("usage:"))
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
                    if owner.as_deref() == Some(child.state.context.session.as_str()) {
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

fn merge_record(db: &Connection, prices: &Prices, parsed: CodexLogRecord) -> rusqlite::Result<bool> {
    let record = parsed.usage;
    if db
        .prepare_cached("SELECT 1 FROM codex_fork_replays WHERE id=?1 AND date=?2")?
        .exists(params![record.id, record.date])?
    {
        return Ok(false);
    }
    if let Some(mut old) = get_record(db, &record.id)? {
        if record.date > old.date {
            return Ok(false);
        }
        if record.date == old.date {
            if !old.tokens.same_counts(&record.tokens) {
                return Ok(false);
            }
            let mut changed = false;
            if parsed.model_from_event && old.model != record.model {
                old.model = record.model;
                changed = true;
            }
            if parsed.discard_timing {
                changed |= old.estimated_duration.take().is_some();
                changed |= old.estimated_first_token.take().is_some();
            } else if old.estimated_duration.is_none() && record.estimated_duration.is_some()
                || old.estimated_first_token.is_none() && record.estimated_first_token.is_some()
            {
                // 两项计时必须使用同一请求起点。
                old.estimated_duration = record.estimated_duration;
                old.estimated_first_token = record.estimated_first_token;
                changed = true;
            }
            if old.reasoning_effort.is_none() && record.reasoning_effort.is_some() {
                old.reasoning_effort = record.reasoning_effort;
                changed = true;
            }
            if old.service_tier_reported.is_none() && record.service_tier_reported.is_some() {
                old.service_tier_reported = record.service_tier_reported;
                changed = true;
            }
            if old.tokens.cache_write_reported.is_none() && record.tokens.cache_write_reported.is_some() {
                old.tokens.cache_write_reported = record.tokens.cache_write_reported;
                changed = true;
            }
            return if changed {
                put_record(db, &old, prices)
            } else {
                Ok(false)
            };
        }
    }
    put_record(db, &record, prices)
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

pub(crate) fn log_reader(path: &Path, offset: u64, size: u64) -> io::Result<BufReader<Box<dyn Read>>> {
    let mut file = File::open(path)?;
    let input: Box<dyn Read> = if path.extension().is_some_and(|ext| ext == "zst") {
        // 默认读取全部拼接帧；解码器的 EOF 校验保留截断/损坏错误。
        Box::new(zstd::stream::read::Decoder::new(file)?)
    } else {
        file.seek(SeekFrom::Start(offset))?;
        Box::new(file.take(size.saturating_sub(offset)))
    };
    Ok(BufReader::with_capacity(256 * 1024, input))
}

fn parse_file(
    path: &Path,
    stamp: Stamp,
    previous: Option<&FileState>,
) -> io::Result<ParsedFile> {
    let compressed = path.extension().is_some_and(|ext| ext == "zst");
    let filename = path.file_name().unwrap_or_default().to_string_lossy();
    let filename = filename.strip_suffix(".zst").unwrap_or(&filename);
    let filename = filename.strip_suffix(".jsonl").unwrap_or(filename);
    let filename_id = filename
        .get(filename.len().saturating_sub(36)..)
        .unwrap_or(filename);
    let valid_uuid = is_uuid(filename_id);
    let session = if valid_uuid { filename_id } else { filename }.to_owned();
    let mut context = previous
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
            reasoning_effort: None,
            service_tier: "standard".into(),
            service_tier_reported: false,
            timer: RequestTimer::default(),
            previous_signature: None,
            line_number: 0,
        });
    let mut records = Vec::new();
    let mut invalid = previous.map_or(0, |p| p.complete_invalid_lines);
    let mut offset = previous.map_or(0, |p| p.offset);
    let mut reader = log_reader(path, offset, stamp.size)?;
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
    Ok(ParsedFile {
        state: FileState {
            stamp,
            invalid_lines: invalid,
            continuation: context.continuation,
            thread_parent: context.thread_parent,
            offset,
            complete_invalid_lines,
            context: checkpoint,
            fork_inputs: Vec::new(),
        },
        complete_through: context.latest_event.filter(|_| complete_tail),
        records,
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
                        .map(|(parent, date)| (parent.to_owned(), date.to_bits()));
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
            self.reasoning_effort = reasoning_effort(payload);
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
            if settings.contains_key("reasoning_effort") || settings.contains_key("effort") {
                self.reasoning_effort = reasoning_effort(settings);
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
                    self.timer.observe_output(date, event.ends_with("_call"), None);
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
                                self.timer.observe_output(date, false, Some(stamp / 1000.0));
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
                f64::from_bits(response.date_bits),
                response.tokens,
                response.model,
                RequestTiming::default(),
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
            reasoning_effort: reasoning_effort(info).or_else(|| self.reasoning_effort.clone()),
            service_tier: self.service_tier.to_lowercase(),
            is_us_only: false,
            service_tier_reported: Some(self.service_tier_reported),
            estimated_duration: timing.duration,
            estimated_first_token: timing.first_token,
        };
        records.push(CodexLogRecord {
            usage,
            model_from_event,
            discard_timing: timing.discard,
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

fn reasoning_effort(fields: &Map<String, Value>) -> Option<String> {
    fields
        .get("reasoning_effort")
        .or_else(|| fields.get("effort"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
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

// 断点中的时钟要和直接解析的时间逐位一致，避免跨扫描的计时阈值和重放判断漂移。
mod clock_bits {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer>(value: &Option<f64>, serializer: S) -> Result<S::Ok, S::Error> {
        value.map(f64::to_bits).serialize(serializer)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f64>, D::Error> {
        Ok(Option::<u64>::deserialize(deserializer)?.map(f64::from_bits))
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct ResponseUsage {
    date_bits: u64,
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
            date_bits: date.to_bits(),
            tokens: token_counts(payload.get("usage")?.as_object()?)?,
            response_id: text("response_id").map(str::to_owned),
            owner: owner.map(str::to_owned),
            model: text("model").map(str::to_owned),
        })
    }
}

#[derive(Default)]
struct RequestTiming {
    duration: Option<f64>,
    first_token: Option<f64>,
    // 区分缺少计时证据和确认旧估算跨越了中断。
    discard: bool,
}

const MAX_OUTPUT_GAP: f64 = 300.0;

// Timing boundaries adapted from farion1231/cc-switch (MIT).
// Copyright (c) 2025 Jason Young. See Resources/ThirdPartyNotices/cc-switch-LICENSE.txt.
#[derive(Clone, Default, Serialize, Deserialize)]
struct RequestTimer {
    #[serde(with = "clock_bits")]
    boundary: Option<f64>,
    #[serde(with = "clock_bits")]
    last_token_count: Option<f64>,
    #[serde(with = "clock_bits")]
    start: Option<f64>,
    #[serde(with = "clock_bits")]
    last_output: Option<f64>,
    #[serde(with = "clock_bits")]
    tool_output_after_model: Option<f64>,
    usage_record: Option<ResponseUsage>,
    #[serde(with = "clock_bits")]
    first_output: Option<f64>,
    starts_with_tool_call: bool,
    #[serde(default)]
    interrupted: bool,
}

impl RequestTimer {
    fn observe_output(&mut self, date: f64, is_tool_call: bool, started: Option<f64>) {
        if self.start.is_none() && self.last_token_count.is_some_and(|last| date - last <= 0.1) {
            return;
        }
        if self.last_output.is_none() {
            self.start = self.boundary;
            self.starts_with_tool_call = is_tool_call;
        }
        // item_completed 写在生成结束时。已知的单项生成时间不能算作输出空档。
        if let Some(previous) = self.last_output.or(self.start) {
            self.interrupted |= started.unwrap_or(date) - previous > MAX_OUTPUT_GAP;
        }
        if let Some(first) = started {
            self.first_output = Some(self.first_output.unwrap_or(first).min(first));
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
    ) -> RequestTiming {
        let timing = self.start.or(self.boundary).and_then(|start| {
            let matched = response.filter(|response| {
                let record = &response.tokens;
                record.input + record.cache_write == tokens.input + tokens.cache_write
                    && record.cached == tokens.cached
                    && record.output == tokens.output
            });
            let end = if let Some(response) = matched {
                Some(f64::from_bits(response.date_bits))
            } else if self
                .tool_output_after_model
                .is_some_and(|tool| date.is_none_or(|stamp| stamp - tool <= 0.1))
            {
                self.last_output
            } else {
                date
            }?;
            let duration = end - start;
            if self.interrupted
                || end - self.last_output.unwrap_or(start) > MAX_OUTPUT_GAP
                || !(0.1..=3600.0).contains(&duration)
            {
                return Some(RequestTiming {
                    discard: true,
                    ..Default::default()
                });
            }
            let first_token = if self.starts_with_tool_call {
                None
            } else {
                self.first_output
                    .map(|first| first - start)
                    .filter(|first| *first > 0.0 && *first <= duration)
            };
            Some(RequestTiming {
                duration: Some(duration),
                first_token,
                discard: false,
            })
        });
        self.reset(date);
        self.last_token_count = date;
        timing.unwrap_or_default()
    }
}
