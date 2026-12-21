use crate::{
    query_usage,
    state::UsageDetails,
    usage_summary::{intervals, Summary, Total, TOTALS},
};
use quota_core::{usage_cost, usage_record, Decimal, UnpricedReason, UsageRecord};
use rusqlite::{
    functions::{Aggregate, Context as SqlContext, FunctionFlags},
    params, params_from_iter,
    types::Value,
    Connection, Result as SqlResult,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use tauri::AppHandle;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filter {
    service: String,
    model: String,
    from: f64,
    to: f64,
    now: f64,
    search: String,
    unknown_model: String,
    unknown_project: String,
    pub(super) after_first: Option<bool>,
    anomaly: Option<Anomaly>,
}

#[derive(Deserialize, Copy, Clone)]
#[serde(rename_all = "camelCase")]
enum Anomaly {
    SlowFirst,
    LowSpeed,
    LargeOutput,
    LowCache,
}

impl Anomaly {
    fn condition(self, after_first: bool) -> &'static str {
        match self {
            Self::SlowFirst => "estimated_first_token >= 3",
            Self::LowSpeed if after_first => "measured_speed < 30",
            Self::LowSpeed => "measured_speed < 20",
            Self::LargeOutput => "output_reported IS NOT 0 AND output >= 4000",
            Self::LowCache => "hit_rate < 0.5",
        }
    }
}

#[derive(Deserialize, Copy, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Group {
    Record,
    Session,
    Project,
    Model,
    Performance,
}

#[derive(Deserialize, Copy, Clone)]
#[serde(rename_all = "camelCase")]
enum Sort {
    Time,
    Cost,
    Input,
    Output,
    Cached,
    CacheWrite,
    Speed,
    FirstToken,
    Last,
    Count,
    Tokens,
    HitRate,
}

#[derive(Deserialize)]
struct Scope {
    kind: Group,
    key: String,
    reason: Option<UnpricedReason>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageQuery {
    filter: Filter,
    group: Group,
    scope: Option<Scope>,
    sort: Sort,
    descending: bool,
    page: usize,
    page_size: usize,
}

#[derive(Serialize)]
struct Row {
    #[serde(flatten)]
    record: UsageRecord,
    speed: Option<f64>,
    cost: Option<Decimal>,
}

#[derive(Serialize)]
struct GroupRow {
    key: String,
    first: Row,
    total: Total,
    last: f64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Metadata {
    project_roots: BTreeMap<String, String>,
    session_titles: BTreeMap<String, String>,
}

impl Metadata {
    fn include(&mut self, data: &UsageDetails, r: &UsageRecord) {
        if let Some(root) = data.project_roots.get(&r.project) {
            self.project_roots.insert(r.project.clone(), root.clone());
        }
        if r.service == "codex" {
            if let Some(title) = data.session_titles.get(&r.session) {
                self.session_titles.insert(r.session.clone(), title.clone());
            }
        }
    }
}

#[derive(Default, Serialize)]
struct Context {
    sessions: BTreeSet<String>,
    directories: BTreeSet<String>,
    tiers: BTreeMap<String, Total>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    total: Total,
    unpriced_tokens: u64,
    models: BTreeSet<String>,
    group_count: usize,
    performance: Vec<ModelPerformance>,
    counts: Option<AnomalyCounts>,
    groups: Vec<GroupRow>,
    records: Vec<Row>,
    metadata: Metadata,
    context: Option<Context>,
}

impl Row {
    fn read(row: &rusqlite::Row<'_>) -> SqlResult<Self> {
        let record = usage_record(row)?;
        Ok(Self {
            speed: record.estimated_output_tokens_per_second(),
            record,
            cost: usage_cost(row, 20)?,
        })
    }
}

// 分组标题和搜索使用最早一条记录，同一时间按原始 ID 决定先后。
struct FirstUsageId;

impl Aggregate<(f64, String), Option<String>> for FirstUsageId {
    fn init(&self, _: &mut SqlContext<'_>) -> SqlResult<(f64, String)> {
        Ok((f64::INFINITY, String::new()))
    }

    fn step(&self, ctx: &mut SqlContext<'_>, first: &mut (f64, String)) -> SqlResult<()> {
        let date = ctx.get::<f64>(0)?;
        if date <= first.0 {
            let id = ctx.get_raw(1).as_str()?;
            if date < first.0 || id < first.1.as_str() {
                first.0 = date;
                id.clone_into(&mut first.1);
            }
        }
        Ok(())
    }

    fn finalize(
        &self,
        _: &mut SqlContext<'_>,
        first: Option<(f64, String)>,
    ) -> SqlResult<Option<String>> {
        Ok(first.map(|(_, id)| id))
    }
}

pub(crate) fn register_functions(db: &Connection) -> SqlResult<()> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    db.create_aggregate_function("first_usage_id", 2, flags, FirstUsageId)?;
    db.create_scalar_function("usage_basename", 2, flags, |ctx| {
        let root = ctx.get_raw(0).as_str()?;
        Ok(root
            .rsplit(['/', '\\'])
            .find(|p| !p.is_empty())
            .unwrap_or(ctx.get_raw(1).as_str()?)
            .to_owned())
    })
}

impl Group {
    fn value(self) -> &'static str {
        match self {
            Self::Session => "r.session",
            Self::Project => "coalesce(r.root, r.project)",
            Self::Model | Self::Performance => "r.model",
            Self::Record => "r.id",
        }
    }

    fn key(self) -> String {
        format!("r.service || ':' || {}", self.value())
    }
}

impl Filter {
    fn selection(&self, group: Group, scope: Option<&Scope>, ids: Option<String>) -> (String, Vec<Value>) {
        let mut args = vec![self.from.into(), self.to.into(), self.now.into()];
        let projects = group == Group::Project
            || !self.search.is_empty()
            || scope.is_some_and(|s| s.kind == Group::Project);
        let source = if projects {
            "r.*, p.root FROM usage_records r LEFT JOIN project_roots p ON p.project = r.project"
        } else {
            "r.* FROM usage_records r"
        };
        let mut sql = format!(
            "WITH base AS NOT MATERIALIZED (SELECT {source}
             WHERE r.date >= ? AND r.date < ? AND r.date <= ?"
        );
        if self.service != "all" {
            sql.push_str(" AND r.service = ?");
            args.push(self.service.clone().into());
        }
        if self.model != "all" {
            sql.push_str(" AND r.model = ?");
            args.push(self.model.clone().into());
        }
        sql.push_str("), selected AS NOT MATERIALIZED (SELECT r.* FROM base r WHERE 1");
        if let Some((kind, (service, value))) =
            scope.and_then(|s| s.key.split_once(':').map(|v| (s.kind, v)))
        {
            sql.push_str(&format!(" AND r.service = ? AND {} = ?", kind.value()));
            args.extend([service.to_owned().into(), value.to_owned().into()]);
        }
        if let Some(ids) = ids {
            sql.push_str(" AND r.id IN (SELECT value FROM json_each(?))");
            args.push(ids.into());
        }
        if !self.search.is_empty() {
            if group == Group::Record {
                sql.push_str(
                    " AND instr(usage_lower(
                     coalesce(CASE WHEN r.service = 'codex' THEN usage_title(r.session) END, '') ||
                     ' ' || r.service || ' ' || r.service || ' ' || r.session || ' ' || r.id ||
                     ' ' || r.project || ' ' || coalesce(r.root, '') || ' ' || r.model ||
                     ' ' || CASE WHEN r.model IN ('unknown', '未知模型') THEN ? ELSE r.model END), ?) > 0"
                );
                args.push(self.unknown_model.clone().into());
            } else {
                let key = group.key();
                let name = if group == Group::Session {
                    "coalesce(CASE WHEN r.service = 'codex' THEN nullif(usage_title(r.session), '') END,
                              usage_basename(coalesce(r.root, r.project), ?))"
                } else {
                    "usage_basename(coalesce(r.root, r.project), ?)"
                };
                sql.push_str(&format!(
                    " AND {key} IN (
                       SELECT f.group_key FROM (
                          SELECT {key} AS group_key, first_usage_id(r.date,r.id) AS first_id
                          FROM base r GROUP BY group_key
                       ) f JOIN base r ON r.id = f.first_id
                       WHERE instr(usage_lower({name} || ' ' || f.group_key || ' ' ||
                                  coalesce(r.root, r.project)), ?) > 0)"
                ));
                args.push(self.unknown_project.clone().into());
            }
            args.push(self.search.clone().into());
        }
        sql.push(')');
        if matches!(group, Group::Record | Group::Performance) {
            sql.push_str(
                ", measured AS NOT MATERIALIZED (
                SELECT selected.*, usage_speed(service,
                    CASE WHEN output_reported IS NOT 0 THEN output END,
                    estimated_duration, estimated_first_token, ?) AS measured_speed,
                    CASE WHEN input_reported IS NOT 0 AND output_reported IS NOT 0
                        AND cached_reported IS NOT 0 THEN cached * 1.0 / (input + cached + cache_write) END AS hit_rate
                FROM selected)",
            );
            args.push(self.after_first.map(i64::from).into());
            if let Some(kind) = self.anomaly {
                sql.push_str(&format!(
                    ", filtered AS NOT MATERIALIZED (SELECT * FROM measured WHERE {})",
                    kind.condition(self.after_first == Some(true))
                ));
            }
        }
        (sql, args)
    }

    fn record_source(&self) -> &'static str {
        if self.anomaly.is_some() {
            "filtered"
        } else {
            "measured"
        }
    }

    pub(super) fn export_query(&self) -> (String, Vec<Value>) {
        let (mut sql, args) = self.selection(Group::Record, None, None);
        sql.push_str(&format!(
            " SELECT * FROM {} ORDER BY date, id",
            self.record_source()
        ));
        (sql, args)
    }
}

impl Sort {
    fn record(self) -> &'static str {
        match self {
            Self::Tokens => "input + output + cached + cache_write",
            Self::Cost => "cost COLLATE decimal",
            Self::Input => "CASE WHEN input_reported IS NOT 0 THEN input END",
            Self::Output => "CASE WHEN output_reported IS NOT 0 THEN output END",
            Self::Cached => "CASE WHEN cached_reported IS NOT 0 THEN cached END",
            Self::CacheWrite => {
                "CASE WHEN cache_write_reported IS 1 OR cache_write > 0 THEN cache_write END"
            }
            Self::Speed => "measured_speed",
            Self::FirstToken => "estimated_first_token",
            Self::HitRate => "hit_rate",
            _ => "date",
        }
    }

    fn group(self) -> &'static str {
        match self {
            Self::Last => "last_date",
            Self::Count => "record_count",
            Self::Cost => "amount COLLATE decimal",
            Self::HitRate => "CASE WHEN incomplete = 0 THEN sum_cached * 1.0 / (sum_input + sum_cached + sum_write) END",
            _ => "sum_input + sum_output + sum_cached + sum_write",
        }
    }
}

fn context(
    db: &Connection,
    sql: &str,
    args: &[Value],
    data: &UsageDetails,
    metadata: &mut Metadata,
) -> SqlResult<Context> {
    let mut result = Context::default();
    let mut sessions = db.prepare(&format!("{sql} SELECT DISTINCT session FROM selected"))?;
    result.sessions = sessions
        .query_map(params_from_iter(args), |r| r.get(0))?
        .collect::<SqlResult<_>>()?;
    let mut directories = db.prepare(&format!(
        "{sql} SELECT DISTINCT project FROM selected WHERE project <> ''"
    ))?;
    result.directories = directories
        .query_map(params_from_iter(args), |r| r.get(0))?
        .collect::<SqlResult<_>>()?;
    for directory in &result.directories {
        if let Some(root) = data.project_roots.get(directory) {
            metadata
                .project_roots
                .insert(directory.clone(), root.clone());
        }
    }
    let mut tiers = db.prepare(&format!(
        "{sql} SELECT CASE lower(service_tier)
              WHEN 'standard' THEN 'Standard' WHEN 'default' THEN 'Standard' WHEN 'auto' THEN 'Standard'
              WHEN 'fast' THEN 'Fast' WHEN 'priority' THEN 'Fast' WHEN 'ultrafast' THEN 'Ultrafast'
              ELSE 'unknown' END AS tier, {TOTALS} FROM selected r GROUP BY tier"
    ))?;
    result.tiers = tiers
        .query_map(params_from_iter(args), |r| Ok((r.get(0)?, Total::read(r)?)))?
        .collect::<SqlResult<_>>()?;
    Ok(result)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AnomalyCounts {
    all: usize,
    slow_first: usize,
    low_speed: usize,
    large_output: usize,
    low_cache: usize,
}

impl AnomalyCounts {
    fn columns(after_first: bool) -> String {
        use Anomaly::*;
        format!(
            "count(*) AS all_records,
            count(*) FILTER (WHERE {}) AS slow_first,
            count(*) FILTER (WHERE {}) AS low_speed,
            count(*) FILTER (WHERE {}) AS large_output,
            count(*) FILTER (WHERE {}) AS low_cache",
            SlowFirst.condition(after_first),
            LowSpeed.condition(after_first),
            LargeOutput.condition(after_first),
            LowCache.condition(after_first)
        )
    }

    fn read(row: &rusqlite::Row<'_>) -> SqlResult<Self> {
        Ok(Self {
            all: row.get("all_records")?,
            slow_first: row.get("slow_first")?,
            low_speed: row.get("low_speed")?,
            large_output: row.get("large_output")?,
            low_cache: row.get("low_cache")?,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ModelPerformance {
    service: String,
    model: String,
    speed: Option<f64>,
    samples: usize,
    median: Option<f64>,
    p95: Option<f64>,
    first_samples: usize,
    slow_first: usize,
}

fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    Some((values[(values.len() - 1) / 2] + values[values.len() / 2]) / 2.0)
}

#[tauri::command]
pub async fn usage_medians(app: AppHandle, filter: Filter) -> Result<[Option<f64>; 2], String> {
    query_usage(&app, move |db, _| {
        let (sql, args) = filter.selection(Group::Performance, None, None);
        let mut query = db.prepare(&format!(
            "{sql} SELECT estimated_first_token, measured_speed FROM measured"
        ))?;
        let mut rows = query.query(params_from_iter(args))?;
        let mut samples = [Vec::new(), Vec::new()];
        while let Some(row) = rows.next()? {
            for (index, values) in samples.iter_mut().enumerate() {
                values.extend(row.get::<_, Option<f64>>(index)?);
            }
        }
        Ok(samples.map(|mut values| {
            values.sort_unstable_by(f64::total_cmp);
            median(&values)
        }))
    })
    .await
}

fn performance(db: &Connection, sql: &str, args: &[Value]) -> SqlResult<Vec<ModelPerformance>> {
    #[derive(Default)]
    struct Samples {
        speeds: Vec<f64>,
        waits: Vec<f64>,
    }
    let mut models = BTreeMap::<(String, String), Samples>::new();
    let mut query = db.prepare(&format!(
        "{sql} SELECT service, model, measured_speed, estimated_first_token FROM measured"
    ))?;
    let mut rows = query.query(params_from_iter(args))?;
    while let Some(row) = rows.next()? {
        let samples = models.entry((row.get(0)?, row.get(1)?)).or_default();
        samples.speeds.extend(row.get::<_, Option<f64>>(2)?);
        samples.waits.extend(row.get::<_, Option<f64>>(3)?);
    }
    Ok(models
        .into_iter()
        .map(|((service, model), mut samples)| {
            let waits = &mut samples.waits;
            waits.sort_unstable_by(f64::total_cmp);
            samples.speeds.sort_unstable_by(f64::total_cmp);
            ModelPerformance {
                service,
                model,
                speed: median(&samples.speeds),
                samples: samples.speeds.len(),
                median: median(waits),
                p95: (waits.len() >= 20).then(|| waits[(waits.len() * 95).div_ceil(100) - 1]),
                first_samples: waits.len(),
                slow_first: waits.len() - waits.partition_point(|&wait| wait < 3.0),
            }
        })
        .collect())
}

fn visit_unpriced(
    db: &Connection,
    filter: &Filter,
    scope: Option<&Scope>,
    mut visit: impl FnMut(UnpricedReason, UsageRecord),
) -> SqlResult<()> {
    let (sql, args) = filter.selection(Group::Model, scope, None);
    let prices = quota_core::usage_prices(db)?;
    let mut query = db.prepare(&format!("{sql} SELECT * FROM selected WHERE cost IS NULL"))?;
    for row in query.query_map(params_from_iter(args), usage_record)? {
        let record = row?;
        let detail = quota_core::price_record_breakdown(&record, &prices);
        let reason = detail.unpriced_reason.ok_or(rusqlite::Error::InvalidQuery)?;
        visit(reason, record);
    }
    Ok(())
}

#[derive(Serialize)]
pub struct UnpricedModel {
    reason: UnpricedReason,
    service: String,
    model: String,
    tokens: Option<u64>,
    count: usize,
}

#[tauri::command]
pub async fn get_unpriced_models(app: AppHandle, filter: Filter) -> Result<Vec<UnpricedModel>, String> {
    query_usage(&app, move |db, _| {
        let mut groups = BTreeMap::new();
        visit_unpriced(db, &filter, None, |reason, record| {
            let key = (reason, record.service, record.model);
            let (tokens, count) = groups.entry(key).or_insert((None, 0));
            let t = record.tokens;
            if t.input_reported != Some(false) || t.output_reported != Some(false)
                || t.cached_reported != Some(false) || t.reported_cache_write().is_some()
            {
                *tokens.get_or_insert(0) += t.total();
            }
            *count += 1;
        })?;
        Ok(groups.into_iter().map(|((reason, service, model), (tokens, count))| {
            UnpricedModel { reason, service, model, tokens, count }
        }).collect())
    }).await
}

fn page(db: &Connection, data: &UsageDetails, q: PageQuery) -> SqlResult<Page> {
    let mut result = Page::default();
    let mut models = db.prepare(
        "SELECT DISTINCT model FROM usage_records INDEXED BY usage_model
         WHERE date <= ?1 AND (?2 = 'all' OR service = ?2)",
    )?;
    result.models = models
        .query_map(params![q.filter.now, q.filter.service], |r| r.get(0))?
        .collect::<SqlResult<_>>()?;

    // 先限定模型和时间，再按计价原因取 ID，让统计、排序和分页共用同一批记录。
    let ids = if let Some(reason) = q.scope.as_ref().and_then(|s| s.reason) {
        let mut ids = Vec::new();
        visit_unpriced(db, &q.filter, q.scope.as_ref(), |actual, record| {
            if actual == reason {
                ids.push(record.id);
            }
        })?;
        Some(serde_json::to_string(&ids).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?)
    } else {
        None
    };
    let (sql, mut args) = q.filter.selection(q.group, q.scope.as_ref(), ids);
    let key = q.group.key();
    let group_count = if matches!(q.group, Group::Record | Group::Performance) {
        "0".to_owned()
    } else {
        format!("count(DISTINCT {key})")
    };
    let source = if q.group == Group::Record {
        q.filter.record_source()
    } else {
        "selected"
    };
    let mut counts = String::new();
    if q.group == Group::Record && q.scope.is_none() {
        let columns = AnomalyCounts::columns(q.filter.after_first == Some(true));
        if q.filter.anomaly.is_some() {
            result.counts = Some(db.query_row(
                &format!("{sql} SELECT {columns} FROM measured"),
                params_from_iter(&args),
                AnomalyCounts::read,
            )?);
        } else {
            counts = format!(", {columns}");
        }
    }
    let totals = format!(
        "{sql} SELECT {TOTALS}, count(DISTINCT r.service || ':' || r.session) AS sessions,
                coalesce(sum(r.input + r.output + r.cached + r.cache_write) FILTER (WHERE r.cost IS NULL), 0) AS unpriced_tokens,
                {group_count} AS group_count{counts} FROM {source} r"
    );
    result.total = db.query_row(&totals, params_from_iter(&args), |row| {
        let mut total = Total::read(row)?;
        total.sessions = row.get("sessions")?;
        result.group_count = row.get("group_count")?;
        result.unpriced_tokens = row.get("unpriced_tokens")?;
        if !counts.is_empty() {
            result.counts = Some(AnomalyCounts::read(row)?);
        }
        Ok(total)
    })?;
    if q.scope.is_some() {
        result.context = Some(context(db, &sql, &args, data, &mut result.metadata)?);
    }

    if q.group == Group::Performance {
        result.performance = performance(db, &sql, &args)?;
        result.group_count = result.performance.len();
        return Ok(result);
    }
    let size = q.page_size.clamp(1, 100);
    let offset = q
        .page
        .saturating_sub(1)
        .saturating_mul(size)
        .min(i64::MAX as usize);
    args.extend([(size as i64).into(), (offset as i64).into()]);
    let direction = if q.descending { "DESC" } else { "ASC" };
    if q.group == Group::Record {
        let order = q.sort.record();
        let mut query = db.prepare(&format!(
            "{sql} SELECT * FROM {source} ORDER BY {order} {direction} NULLS LAST, id LIMIT ? OFFSET ?"
        ))?;
        let mut rows = query.query(params_from_iter(&args))?;
        while let Some(row) = rows.next()? {
            let mut item = Row::read(row)?;
            item.speed = row.get("measured_speed")?;
            result.metadata.include(data, &item.record);
            result.records.push(item);
        }
    } else {
        let order = format!("{} {direction} NULLS LAST, group_key", q.sort.group());
        let mut query = db.prepare(&format!(
            "{sql}, grouped AS (
                SELECT {key} AS group_key, first_usage_id(r.date, r.id) AS first_id,
                       max(r.date) AS last_date, {TOTALS} FROM selected r GROUP BY group_key
             ), page AS (
                SELECT * FROM grouped ORDER BY {order} LIMIT ? OFFSET ?
             )
             SELECT r.*, page.* FROM page JOIN usage_records r ON r.id = page.first_id ORDER BY {order}"
        ))?;
        let mut rows = query.query(params_from_iter(&args))?;
        while let Some(row) = rows.next()? {
            let first = Row::read(row)?;
            result.metadata.include(data, &first.record);
            result.groups.push(GroupRow {
                key: row.get("group_key")?,
                first,
                total: Total::read(row)?,
                last: row.get("last_date")?,
            });
        }
    }
    Ok(result)
}

#[tauri::command]
pub async fn get_usage_page(app: AppHandle, query: PageQuery) -> Result<Page, String> {
    query_usage(&app, move |db, data| page(db, data, query)).await
}

#[derive(Default, Serialize)]
struct Bucket {
    total: Total,
    codex: Summary,
    antigravity: Summary,
    models: Vec<ModelTotal>,
}

#[derive(Serialize)]
struct ModelTotal {
    name: String,
    service: String,
    total: Summary,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    previous: Summary,
    buckets: BTreeMap<usize, Bucket>,
    activity: Vec<Summary>,
    has_history: bool,
}

#[tauri::command]
pub async fn get_usage_overview(
    app: AppHandle,
    filter: Filter,
    previous: Option<[f64; 2]>,
    starts: Vec<f64>,
    days: Vec<f64>,
) -> Result<Overview, String> {
    query_usage(&app, move |db, _| {
        let has_history = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM usage_records
             WHERE date <= ?1 AND (?2 = 'all' OR service = ?2) AND (?3 = 'all' OR model = ?3))",
            params![filter.now, filter.service, filter.model],
            |row| row.get(0),
        )?;
        let mut result = Overview {
            previous: Summary::default(),
            buckets: BTreeMap::new(),
            activity: days.iter().map(|_| Summary::default()).collect(),
            has_history,
        };
        if !has_history {
            return Ok(result);
        }
        let mut bounds = days.clone();
        bounds.extend(&starts);
        bounds.extend([filter.from, filter.to]);
        if let Some(range) = previous {
            bounds.extend(range);
        }
        intervals(
            db,
            bounds,
            &filter.service,
            &filter.model,
            filter.now,
            |start, service, model, total| {
                let day = days.partition_point(|date| *date <= start);
                if day > 0 {
                    result.activity[day - 1].merge(&total.summary);
                }
                if previous.is_some_and(|[from, to]| start >= from && start < to) {
                    result.previous.merge(&total.summary);
                }
                let index = starts.partition_point(|date| *date <= start);
                if start < filter.from || start >= filter.to || index == 0 {
                    return;
                }
                let bucket = result.buckets.entry(index - 1).or_default();
                bucket.total.merge(&total);
                if service == "codex" {
                    bucket.codex.merge(&total.summary);
                } else {
                    bucket.antigravity.merge(&total.summary);
                }
                if filter.model == "all" {
                    if let Some(item) = bucket
                        .models
                        .iter_mut()
                        .find(|m| m.name == model && m.service == service)
                    {
                        item.total.merge(&total.summary);
                    } else {
                        bucket.models.push(ModelTotal {
                            name: model.to_owned(),
                            service: service.to_owned(),
                            total: total.summary,
                        });
                    }
                }
            },
        )?;
        Ok(result)
    })
    .await
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    records: Vec<Row>,
    metadata: Metadata,
    codex_thread_parents: BTreeMap<String, String>,
    local_codex_threads: Vec<String>,
}

#[tauri::command]
pub async fn get_usage_session(
    app: AppHandle,
    filter: Filter,
    key: String,
) -> Result<Session, String> {
    query_usage(&app, move |db, data| {
        let mut result = Session::default();
        let Some((service, root)) = key.split_once(':') else {
            return Ok(result);
        };
        if filter.service != "all" && filter.service != service {
            return Ok(result);
        }
        let mut threads = HashSet::from([root]);
        if service == "codex" {
            let mut children = BTreeMap::<&str, Vec<&str>>::new();
            for (child, parent) in &data.codex_thread_parents {
                children.entry(parent).or_default().push(child);
            }
            let mut stack = vec![root];
            while let Some(parent) = stack.pop() {
                for &child in children.get(parent).into_iter().flatten() {
                    if threads.insert(child) {
                        result
                            .codex_thread_parents
                            .insert(child.into(), parent.into());
                        stack.push(child);
                    }
                }
            }
            result.local_codex_threads = threads
                .iter()
                .filter(|id| data.local_codex_threads.contains(**id))
                .map(|id| id.to_string())
                .collect();
        }
        let ids = serde_json::to_string(&threads)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        // 直接按时间排序会让 SQLite 选择服务时间索引，扫描该服务的所有会话。
        let mut statement = db.prepare(
            "SELECT * FROM usage_records INDEXED BY usage_session
             WHERE service = ?1 AND session IN (SELECT value FROM json_each(?2))
             AND date >= ?3 AND date < ?4 AND date <= ?5 AND (?6 = 'all' OR model = ?6)
             ORDER BY date, id",
        )?;
        let mut rows = statement.query(params![
            service,
            ids,
            filter.from,
            filter.to,
            filter.now,
            filter.model
        ])?;
        while let Some(row) = rows.next()? {
            let item = Row::read(row)?;
            result.metadata.include(data, &item.record);
            result.records.push(item);
        }
        Ok(result)
    })
    .await
}
