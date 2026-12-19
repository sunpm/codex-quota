// Title sources and the distinct-title query follow cc-switch (MIT).
// Copyright (c) 2025 Jason Young. See Resources/ThirdPartyNotices/cc-switch-LICENSE.txt.
use quota_core::Stamp;
use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct SessionIndexEntry {
    id: String,
    thread_name: String,
}

#[derive(Default, Deserialize)]
struct TitleConfig {
    sqlite_home: Option<String>,
}

type Titles = BTreeMap<String, String>;

#[derive(Default)]
pub struct TitleReader {
    sessions: Vec<String>,
    index_stamp: Option<Stamp>,
    index: Titles,
    // 成功读取后至少包含 config.toml 的状态。读取失败时留空，下次扫描重试。
    database_sources: Vec<(PathBuf, Option<Stamp>)>,
}

impl TitleReader {
    pub fn read(
        &mut self,
        codex_home: &Path,
        db: &Connection,
        records_changed: bool,
        warnings: &mut Vec<String>,
    ) -> rusqlite::Result<Option<Titles>> {
        if records_changed {
            self.sessions = db
                .prepare("SELECT DISTINCT session FROM usage_records WHERE service='codex'")?
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
        }
        let index_changed = self
            .refresh_index(&codex_home.join("session_index.jsonl"))
            .unwrap_or_else(|_| {
                warnings.push("会话标题索引无法读取，用量统计不受影响。".into());
                true
            });
        if !records_changed
            && !index_changed
            && !self.database_sources.is_empty()
            && self
                .database_sources
                .iter()
                .all(|(path, old)| Stamp::optional(path).is_ok_and(|now| now == *old))
        {
            return Ok(None);
        }

        let mut titles = self.read_databases(codex_home, warnings);
        let mut matched = Titles::new();
        for id in &self.sessions {
            if let Some(title) = titles.remove(id).or_else(|| self.index.get(id).cloned()) {
                matched.insert(id.clone(), title);
            }
        }
        Ok(Some(matched))
    }

    fn refresh_index(&mut self, path: &Path) -> io::Result<bool> {
        let stamp = Stamp::optional(path);
        if stamp.as_ref().is_ok_and(|stamp| stamp == &self.index_stamp) {
            return Ok(false);
        }
        self.index.clear();
        self.index_stamp = None;
        if let Some(stamp) = stamp? {
            self.index = read_index(path)?;
            self.index_stamp = Some(stamp);
        }
        Ok(true)
    }

    fn read_databases(&mut self, codex_home: &Path, warnings: &mut Vec<String>) -> Titles {
        let mut issues = Vec::new();
        let mut sources = vec![codex_home.join("config.toml")];
        let paths = database_paths(codex_home, &mut issues);
        for path in &paths {
            sources.push(path.clone());
            sources.push(path.with_extension("sqlite-wal"));
        }
        let stamps = sources
            .into_iter()
            .map(|path| Stamp::optional(&path).map(|stamp| (path, stamp)))
            .collect::<io::Result<Vec<_>>>();
        let mut titles = Titles::new();
        for path in paths {
            if path.exists() && read_database(&path, &mut titles).is_err() {
                issues.push("会话标题数据库无法读取，暂使用标题索引或项目名。".into());
            }
        }
        if issues.is_empty() {
            self.database_sources = stamps.unwrap_or_default();
        } else {
            self.database_sources.clear();
            issues.dedup();
            warnings.extend(issues);
        }
        titles
    }
}

fn database_paths(codex_home: &Path, warnings: &mut Vec<String>) -> Vec<PathBuf> {
    let mut paths = vec![codex_home.join("state_5.sqlite")];
    match database_override(codex_home) {
        Ok(Some(directory)) => {
            let path = directory.join("state_5.sqlite");
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        Ok(None) => {}
        Err(()) => warnings.push("Codex 标题目录配置无法读取，暂使用默认目录。".into()),
    }
    paths
}

fn read_index(path: &Path) -> io::Result<Titles> {
    let file = File::open(path)?;
    let mut titles = Titles::new();
    for line in BufReader::new(file).lines() {
        let line = line?;
        let Ok(entry) = serde_json::from_str::<SessionIndexEntry>(&line) else {
            continue;
        };
        let id = entry.id.trim();
        let title = entry.thread_name.trim();
        if !id.is_empty() && !title.is_empty() {
            titles.insert(id.to_owned(), title.chars().take(200).collect());
        }
    }
    Ok(titles)
}

fn database_override(codex_home: &Path) -> Result<Option<PathBuf>, ()> {
    let config = match fs::read_to_string(codex_home.join("config.toml")) {
        Ok(text) => toml::from_str::<TitleConfig>(&text).map_err(|_| ())?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => TitleConfig::default(),
        Err(_) => return Err(()),
    };
    let path = config
        .sqlite_home
        .filter(|path| !path.trim().is_empty())
        .or_else(|| std::env::var("CODEX_SQLITE_HOME").ok());
    let Some(path) = path
        .map(|path| path.trim().to_owned())
        .filter(|path| !path.is_empty())
    else {
        return Ok(None);
    };
    let resolved = if path == "~" {
        dirs::home_dir().ok_or(())?
    } else if let Some(rest) = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\")) {
        dirs::home_dir().ok_or(())?.join(rest)
    } else {
        PathBuf::from(path)
    };
    Ok(Some(resolved))
}

fn read_database(path: &Path, titles: &mut Titles) -> rusqlite::Result<()> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    // Some Codex titles duplicate the full first message; exclude those without loading message bodies.
    let mut statement = connection.prepare(
        "SELECT id, substr(trim(title), 1, 200) FROM threads WHERE trim(title) <> '' \
         AND (first_user_message IS NULL OR trim(title) <> trim(first_user_message))",
    )?;
    for row in statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })? {
        let (id, title) = row?;
        titles.insert(id, title);
    }
    Ok(())
}
