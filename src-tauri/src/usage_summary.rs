use quota_core::{usage_cost, Decimal};
use rusqlite::{params, Connection, Result, Row};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    tokens: u64,
    count: usize,
    priced: usize,
    unpriced: usize,
    amount: Decimal,
    hit_rate: Option<f64>,
    incomplete: usize,
    #[serde(skip)]
    incoming: u64,
    #[serde(skip)]
    cached: u64,
}

#[cfg(target_os = "macos")]
#[derive(Clone)]
pub struct TrayToday {
    pub start: i64,
    pub revision: u64,
    pub tokens: u64,
    pub cost: Option<Decimal>,
}

impl Summary {
    #[cfg(target_os = "macos")]
    pub fn tray_today(&self, start: i64, revision: u64) -> TrayToday {
        TrayToday {
            start,
            revision,
            tokens: self.tokens,
            cost: (self.count == 0 || self.priced > 0).then_some(self.amount),
        }
    }

    pub(super) fn merge(&mut self, other: &Summary) {
        self.tokens += other.tokens;
        self.count += other.count;
        self.priced += other.priced;
        self.unpriced += other.unpriced;
        self.amount += other.amount;
        self.incomplete += other.incomplete;
        self.incoming += other.incoming;
        self.cached += other.cached;
        self.hit_rate = (self.incomplete == 0 && self.incoming > 0)
            .then(|| self.cached as f64 / self.incoming as f64);
    }
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Total {
    #[serde(flatten)]
    pub summary: Summary,
    input: u64,
    output: u64,
    cached: u64,
    cache_write: u64,
    input_known: bool,
    output_known: bool,
    cached_known: bool,
    cache_write_known: bool,
    pub sessions: usize,
}

pub(super) const TOTALS: &str = "
    count(*) AS record_count, count(r.cost) AS priced, decimal_sum(r.cost) AS amount,
    sum(r.input) AS sum_input, sum(r.output) AS sum_output,
    sum(r.cached) AS sum_cached, sum(r.cache_write) AS sum_write,
    min(r.input_reported IS NOT 0) AS input_known,
    min(r.output_reported IS NOT 0) AS output_known,
    min(r.cached_reported IS NOT 0) AS cached_known,
    min(r.cache_write_reported IS 1 OR r.cache_write > 0) AS write_known,
    sum(r.input_reported IS 0 OR r.output_reported IS 0 OR r.cached_reported IS 0) AS incomplete";

impl Total {
    pub(super) fn read(row: &Row<'_>) -> Result<Self> {
        let count = row.get("record_count")?;
        if count == 0 {
            return Ok(Self::default());
        }
        let priced = row.get("priced")?;
        let input = row.get("sum_input")?;
        let output = row.get("sum_output")?;
        let cached = row.get("sum_cached")?;
        let cache_write = row.get("sum_write")?;
        let incoming = input + cached + cache_write;
        let incomplete = row.get("incomplete")?;
        Ok(Self {
            summary: Summary {
                tokens: incoming + output,
                count,
                priced,
                unpriced: count - priced,
                amount: usage_cost(row, row.as_ref().column_index("amount")?)?.unwrap_or_default(),
                hit_rate: (incomplete == 0 && incoming > 0)
                    .then(|| cached as f64 / incoming as f64),
                incomplete,
                incoming,
                cached,
            },
            input,
            output,
            cached,
            cache_write,
            input_known: row.get("input_known")?,
            output_known: row.get("output_known")?,
            cached_known: row.get("cached_known")?,
            cache_write_known: row.get("write_known")?,
            sessions: 0,
        })
    }

    pub(super) fn merge(&mut self, other: &Total) {
        let first = self.summary.count == 0;
        self.input_known = (first || self.input_known) && other.input_known;
        self.output_known = (first || self.output_known) && other.output_known;
        self.cached_known = (first || self.cached_known) && other.cached_known;
        self.cache_write_known = (first || self.cache_write_known) && other.cache_write_known;
        self.input += other.input;
        self.output += other.output;
        self.cached += other.cached;
        self.cache_write += other.cache_write;
        self.summary.merge(&other.summary);
    }
}

pub fn today(db: &Connection, service: &str, from: f64, now: f64) -> Result<Summary> {
    db.query_row(
        &format!(
            "SELECT {TOTALS} FROM usage_records r
                  WHERE date >= ? AND date <= ? AND (? = 'all' OR service = ?)"
        ),
        params![from, now, service, service],
        |row| Ok(Total::read(row)?.summary),
    )
}

// 用本地日界线、趋势和对比区间的并集切分时间，同一条记录只参与一次数据库聚合。
pub(super) fn intervals(
    db: &Connection,
    mut bounds: Vec<f64>,
    service: &str,
    model: &str,
    now: f64,
    mut visit: impl FnMut(f64, &str, &str, Total),
) -> Result<()> {
    bounds.sort_unstable_by(f64::total_cmp);
    bounds.dedup();
    let times = serde_json::to_string(&bounds)
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    let mut statement = db.prepare(&format!(
        "WITH periods AS (
            SELECT key AS idx, value AS begin, lead(value, 1, 1e999) OVER (ORDER BY key) AS end
            FROM json_each(?1)
         )
         SELECT idx, r.service, r.model, {TOTALS}
         FROM periods CROSS JOIN usage_records r
         WHERE r.date >= periods.begin AND r.date < periods.end AND r.date <= ?2
           AND (?3 = 'all' OR r.service = ?3) AND (?4 = 'all' OR r.model = ?4)
         GROUP BY idx, r.service, r.model"
    ))?;
    let mut rows = statement.query(params![times, now, service, model])?;
    while let Some(row) = rows.next()? {
        let start = bounds[row.get::<_, usize>(0)?];
        visit(
            start,
            row.get_ref(1)?.as_str()?,
            row.get_ref(2)?.as_str()?,
            Total::read(row)?,
        );
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraySummary {
    last24h: Summary,
    last30d: Summary,
    total: Summary,
    days: Vec<Summary>,
}

pub fn tray(db: &Connection, service: &str, starts: &[f64], now: f64) -> Result<TraySummary> {
    let mut result = TraySummary {
        last24h: Summary::default(),
        last30d: Summary::default(),
        total: Summary::default(),
        days: starts.iter().map(|_| Summary::default()).collect(),
    };
    let from = starts[starts.len() - 30];
    let mut bounds = starts.to_vec();
    bounds.extend([f64::MIN, now - 86_400.0]);
    intervals(db, bounds, service, "all", now, |start, _, _, total| {
        result.total.merge(&total.summary);
        if start >= now - 86_400.0 {
            result.last24h.merge(&total.summary);
        }
        if start >= from {
            result.last30d.merge(&total.summary);
        }
        let day = starts.partition_point(|date| *date <= start);
        if day > 0 {
            result.days[day - 1].merge(&total.summary);
        }
    })?;
    Ok(result)
}

#[derive(Default, Serialize)]
pub struct ModelUsage {
    count: usize,
    unpriced: usize,
}

pub fn models(db: &Connection, service: &str) -> Result<BTreeMap<String, ModelUsage>> {
    let mut statement = db.prepare(
        "SELECT model, count(*), count(*) - count(cost)
         FROM usage_records WHERE service = ? GROUP BY model",
    )?;
    let mut result = BTreeMap::<String, ModelUsage>::new();
    let mut rows = statement.query([service])?;
    while let Some(row) = rows.next()? {
        let model = row.get_ref(0)?.as_str()?.to_lowercase();
        let usage = result.entry(model).or_default();
        usage.count += row.get::<_, usize>(1)?;
        usage.unpriced += row.get::<_, usize>(2)?;
    }
    Ok(result)
}
