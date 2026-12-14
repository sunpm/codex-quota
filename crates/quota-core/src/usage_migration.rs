use super::{put_record, Prices};
use crate::{is_anthropic_model, UsageRecord, SWIFT_EPOCH_OFFSET};
use rusqlite::{params, Connection};
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, Visitor};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fmt,
    fs::File,
    io::{self, BufReader},
    path::Path,
    time::SystemTime,
};

pub(super) fn import(db: &Connection, path: &Path, prices: &Prices) -> Result<(), String> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err("已保存历史无法读取，原文件已保留。".into()),
    };
    let mut json =
        serde_json::Deserializer::from_reader(BufReader::with_capacity(256 * 1024, file));
    (&mut json)
        .deserialize_map(History { db, prices })
        .and_then(|()| json.end())
        .map_err(|_| "用量历史迁移失败，原文件已保留。请检查历史文件和可用磁盘空间后重试。".into())
}

struct History<'a> {
    db: &'a Connection,
    prices: &'a Prices,
}

impl<'de> Visitor<'de> for History<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("usage history")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<(), M::Error> {
        let mut version = None;
        let mut count = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "version" => version = Some(map.next_value::<u32>()?),
                "records" => count = Some(map.next_value_seed(Records(&self))?),
                "projectRoots" => {
                    let mut stmt = self
                        .db
                        .prepare("INSERT INTO project_roots VALUES (?,?)")
                        .map_err(M::Error::custom)?;
                    for (project, root) in map.next_value::<BTreeMap<String, String>>()? {
                        stmt.execute([project, root]).map_err(M::Error::custom)?;
                    }
                }
                "codexForkReplays" => {
                    // 旧文件只有 records 的 date 使用 Swift 纪元，重放时间已经是 Unix 秒。
                    let mut stmt = self
                        .db
                        .prepare("INSERT OR IGNORE INTO codex_fork_replays VALUES (?,?)")
                        .map_err(M::Error::custom)?;
                    for (id, dates) in map.next_value::<BTreeMap<String, Vec<f64>>>()? {
                        for date in dates {
                            stmt.execute(params![id, date]).map_err(M::Error::custom)?;
                        }
                    }
                }
                "antigravityImportTimes" => {
                    let mut stmt = self
                        .db
                        .prepare("INSERT INTO antigravity_import_times VALUES (?,?)")
                        .map_err(M::Error::custom)?;
                    for (session, time) in map.next_value::<BTreeMap<String, SystemTime>>()? {
                        let time = serde_json::to_string(&time).map_err(M::Error::custom)?;
                        stmt.execute([session, time]).map_err(M::Error::custom)?;
                    }
                }
                _ => {
                    let value = map.next_value::<Value>()?;
                    self.db
                        .execute(
                            "INSERT INTO legacy_metadata VALUES (?,?)",
                            [key, value.to_string()],
                        )
                        .map_err(M::Error::custom)?;
                }
            }
        }
        if version != Some(1) {
            return Err(M::Error::custom("unsupported history version"));
        }
        let saved: (usize, usize) = self.db.query_row(
            "SELECT (SELECT count(*) FROM usage_records), (SELECT count(*) FROM legacy_records)",
            [], |r| Ok((r.get(0)?, r.get(1)?)),
        ).map_err(M::Error::custom)?;
        if count != Some(saved) {
            return Err(M::Error::custom("incomplete history"));
        }
        Ok(())
    }
}

struct Records<'a>(&'a History<'a>);

impl<'de> DeserializeSeed<'de> for Records<'_> {
    type Value = (usize, usize);

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for Records<'_> {
    type Value = (usize, usize);

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a map of usage records")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
        let mut counts = (0, 0);
        let mut legacy = self
            .0
            .db
            .prepare("INSERT INTO legacy_records VALUES (?,?,?,?)")
            .map_err(M::Error::custom)?;
        while let Some((id, value)) = map.next_entry::<String, Value>()? {
            let service = value.get("service").and_then(Value::as_str);
            let model = value.get("model").and_then(Value::as_str);
            if service.is_some_and(is_anthropic_model) || model.is_some_and(is_anthropic_model) {
                continue;
            }
            if service == Some("codex")
                || (service == Some("antigravity") && id.starts_with("antigravity:v2:"))
            {
                let mut record: UsageRecord =
                    serde_json::from_value(value).map_err(M::Error::custom)?;
                if record.id != id || !record.tokens.valid_history() {
                    return Err(M::Error::custom("invalid usage record"));
                }
                record.date += SWIFT_EPOCH_OFFSET;
                put_record(self.0.db, &record, self.0.prices).map_err(M::Error::custom)?;
                counts.0 += 1;
            } else {
                let project = value.get("project").and_then(Value::as_str);
                legacy
                    .execute(params![id, service, project, value.to_string()])
                    .map_err(M::Error::custom)?;
                counts.1 += 1;
            }
        }
        Ok(counts)
    }
}
