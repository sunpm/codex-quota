use crate::{
    is_anthropic_model, lookup_price, price_record_breakdown, Decimal, ModelPricing, UsageRecord, UsageTokens,
};
use rusqlite::{
    functions::{Aggregate, Context, FunctionFlags},
    params, Connection, OpenFlags, OptionalExtension, Row, Transaction,
};
use std::{collections::BTreeMap, path::Path, time::Duration};

#[path = "usage_migration.rs"]
mod migration;

type Prices = BTreeMap<String, ModelPricing>;

pub(crate) fn db_error(error: rusqlite::Error) -> String {
    format!("无法读写用量数据库：{error}")
}

pub fn open(path: &Path, prices: &Prices) -> Result<Connection, String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| format!("无法创建用量数据库：{e}"))?;
    }
    let mut db = Connection::open(path).map_err(db_error)?;
    db.busy_timeout(Duration::from_secs(5)).map_err(db_error)?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;")
        .map_err(db_error)?;
    let tx = db.transaction().map_err(db_error)?;
    let version: u32 = tx
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(db_error)?;
    match version {
        0 => {
            tx.execute_batch(include_str!("usage_schema.sql"))
                .map_err(db_error)?;
            migration::import(&tx, &path.with_file_name("usage-history.json"), prices)?;
            prune_projects(&tx).map_err(db_error)?;
            save_prices(&tx, prices).map_err(db_error)?;
        }
        1 | 2 => {
            if version == 1 {
                // 只重扫 Codex 源文件，为可追溯的历史请求补录思考强度。
                tx.execute_batch(
                    "ALTER TABLE usage_records ADD COLUMN reasoning_effort TEXT;
                     DELETE FROM scan_sources WHERE service='codex';",
                )
                .map_err(db_error)?;
            }
            remove_anthropic_usage(&tx).map_err(db_error)?;
            reprice(&tx, prices).map_err(db_error)?;
        }
        _ => return Err("用量数据库版本暂不兼容，请使用更新版本的应用。".into()),
    }
    if version < 2 {
        tx.pragma_update(None, "user_version", 2).map_err(db_error)?;
    }
    tx.commit().map_err(db_error)?;
    // 新库先提交迁移，避免 WAL 再保留一整份首次导入的页面。
    db.pragma_update(None, "journal_mode", "WAL")
        .map_err(db_error)?;
    Ok(db)
}

fn remove_anthropic_usage(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.create_scalar_function("is_anthropic", 1, FunctionFlags::SQLITE_UTF8, |ctx| {
        Ok(ctx.get_raw(0).as_str_or_null()?.is_some_and(is_anthropic_model))
    })?;
    // Group on the model index so the predicate runs once per model, not once per request.
    let active = tx.execute(
        "DELETE FROM usage_records WHERE (service, model) IN (
            SELECT service, model FROM usage_records GROUP BY service, model
            HAVING is_anthropic(service) OR is_anthropic(model)
        )", [],
    )?;
    let legacy = tx.execute(
        "DELETE FROM legacy_records
         WHERE is_anthropic(service) OR is_anthropic(json_extract(value, '$.model'))", [],
    )?;
    if active + legacy > 0 {
        prune_projects(tx)?;
    }
    Ok(())
}

pub(crate) fn prune_projects(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute(
        "DELETE FROM project_roots WHERE project NOT IN (
            SELECT project FROM usage_records UNION SELECT project FROM legacy_records WHERE project IS NOT NULL
        )", [],
    )?;
    Ok(())
}

pub fn open_reader(path: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.busy_timeout(Duration::from_secs(5))?;
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    db.create_scalar_function("usage_speed", 5, flags, |ctx| {
        Ok(crate::usage::output_speed(
            ctx.get_raw(0).as_str()?,
            ctx.get(1)?,
            ctx.get(2)?,
            ctx.get(3)?,
            ctx.get(4)?,
        ))
    })?;
    db.create_scalar_function("usage_lower", 1, flags, |ctx| {
        Ok(ctx.get::<String>(0)?.to_lowercase())
    })?;
    db.create_aggregate_function("decimal_sum", 1, flags, DecimalSum)?;
    db.create_collation("decimal", |a, b| {
        // 仅用于本模块写入的 Decimal 文本及 decimal_sum 的输出。
        Decimal::from_str_exact(a)
            .ok()
            .cmp(&Decimal::from_str_exact(b).ok())
    })?;
    Ok(db)
}

struct DecimalSum;

impl Aggregate<Option<Decimal>, Option<String>> for DecimalSum {
    fn init(&self, _: &mut Context<'_>) -> rusqlite::Result<Option<Decimal>> {
        Ok(None)
    }

    fn step(&self, ctx: &mut Context<'_>, acc: &mut Option<Decimal>) -> rusqlite::Result<()> {
        if let Some(value) = ctx.get_raw(0).as_str_or_null()? {
            *acc.get_or_insert(Decimal::ZERO) += parse_cost(value)?;
        }
        Ok(())
    }

    fn finalize(
        &self,
        _: &mut Context<'_>,
        acc: Option<Option<Decimal>>,
    ) -> rusqlite::Result<Option<String>> {
        Ok(acc.flatten().map(|v| v.to_string()))
    }
}

fn parse_cost(value: &str) -> rusqlite::Result<Decimal> {
    Decimal::from_str_exact(value).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

pub fn usage_cost(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<Decimal>> {
    row.get_ref(index)?
        .as_str_or_null()?
        .map(parse_cost)
        .transpose()
}

pub fn usage_record(row: &Row<'_>) -> rusqlite::Result<UsageRecord> {
    Ok(UsageRecord {
        id: row.get(0)?,
        service: row.get(1)?,
        session: row.get(2)?,
        project: row.get(3)?,
        model: row.get(4)?,
        date: row.get(5)?,
        tokens: UsageTokens {
            input: row.get(6)?,
            output: row.get(7)?,
            cached: row.get(8)?,
            cache_write: row.get(9)?,
            cache_write_long: row.get(10)?,
            cache_write_reported: row.get(11)?,
            input_reported: row.get(12)?,
            output_reported: row.get(13)?,
            cached_reported: row.get(14)?,
        },
        reasoning_effort: row.get("reasoning_effort")?,
        service_tier: row.get(15)?,
        is_us_only: row.get(16)?,
        service_tier_reported: row.get(17)?,
        estimated_duration: row.get(18)?,
        estimated_first_token: row.get(19)?,
    })
}

pub(crate) fn get_record(db: &Connection, id: &str) -> rusqlite::Result<Option<UsageRecord>> {
    db.prepare_cached("SELECT * FROM usage_records WHERE id=?")?
        .query_row([id], usage_record)
        .optional()
}

fn amounts(record: &UsageRecord, prices: &Prices) -> [Option<String>; 5] {
    let breakdown = price_record_breakdown(record, prices);
    let Some(total) = breakdown.total else {
        return Default::default();
    };
    let mut values = [Some(total), None, None, None, None];
    for part in breakdown.components {
        let index = match part.kind {
            "input" => 1,
            "output" => 2,
            "cached" => 3,
            "cacheWrite" | "cacheWriteLong" => 4,
            _ => continue,
        };
        if let Some(amount) = part.amount {
            *values[index].get_or_insert(Decimal::ZERO) += amount;
        }
    }
    values.map(|amount| amount.map(|v| v.to_string()))
}

pub(crate) fn put_record(
    db: &Connection,
    r: &UsageRecord,
    prices: &Prices,
) -> rusqlite::Result<bool> {
    // A later source can resolve a previously unknown model for this same request.
    if is_anthropic_model(&r.model) {
        return db.prepare_cached("DELETE FROM usage_records WHERE id=?")?
            .execute([&r.id])
            .map(|deleted| deleted != 0);
    }
    let t = &r.tokens;
    let costs = amounts(r, prices);
    db.prepare_cached(
        "INSERT OR REPLACE INTO usage_records VALUES (
            ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26
        )",
    )?.execute(params![
        r.id, r.service, r.session, r.project, r.model, r.date,
        t.input, t.output, t.cached, t.cache_write, t.cache_write_long,
        t.cache_write_reported, t.input_reported, t.output_reported, t.cached_reported,
        r.service_tier, r.is_us_only, r.service_tier_reported,
        r.estimated_duration, r.estimated_first_token,
        costs[0], costs[1], costs[2], costs[3], costs[4], r.reasoning_effort
    ])?;
    Ok(true)
}

pub fn usage_prices(db: &Connection) -> rusqlite::Result<Prices> {
    let json: String = db.query_row("SELECT catalog FROM usage_pricing", [], |r| r.get(0))?;
    serde_json::from_str(&json).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn save_prices(db: &Connection, prices: &Prices) -> rusqlite::Result<()> {
    let json = serde_json::to_string(prices)
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    db.execute("INSERT OR REPLACE INTO usage_pricing VALUES (1, ?)", [json])?;
    Ok(())
}

pub fn reprice(tx: &Transaction<'_>, prices: &Prices) -> rusqlite::Result<()> {
    let old = usage_prices(tx)?;
    if old == *prices {
        return Ok(());
    }
    // 比较最终匹配的价格，覆盖基础模型、日期后缀与别名。
    let mut models = tx.prepare("SELECT DISTINCT service, model FROM usage_records")?;
    let mut read = tx.prepare("SELECT * FROM usage_records WHERE service=? AND model=?")?;
    let mut write = tx.prepare(
        "UPDATE usage_records SET cost=?, cost_input=?, cost_output=?, cost_cached=?, cost_write=? WHERE id=?",
    )?;
    for model in models.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })? {
        let (service, model) = model?;
        if lookup_price(&service, &model, &old) == lookup_price(&service, &model, prices) {
            continue;
        }
        for record in read.query_map([service, model], usage_record)? {
            let record = record?;
            let costs = amounts(&record, prices);
            write.execute(params![
                costs[0], costs[1], costs[2], costs[3], costs[4], record.id
            ])?;
        }
    }
    save_prices(tx, prices)
}
