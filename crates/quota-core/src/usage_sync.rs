use crate::{Decimal, UsageRecord};
use chrono::{DateTime, Datelike, Months, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Service {
    Codex,
    Antigravity,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MinuteUsage {
    /// Unix seconds at the start of the UTC minute.
    pub minute: i64,
    pub service: Service,
    pub model: String,
    pub input: u64,
    pub output: u64,
    pub cached: u64,
    pub cache_write: u64,
    pub input_known: bool,
    pub output_known: bool,
    pub cached_known: bool,
    pub cache_write_known: bool,
    pub incomplete: u64,
    pub count: u64,
    pub priced: u64,
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
}

impl MinuteUsage {
    fn add(&mut self, record: &UsageRecord) -> Result<(), String> {
        let tokens = &record.tokens;
        let add_tokens =
            |sum: u64, count: u64| sum.checked_add(count).ok_or("Token 合计超出范围。");
        self.input = add_tokens(self.input, tokens.input)?;
        self.output = add_tokens(self.output, tokens.output)?;
        self.cached = add_tokens(self.cached, tokens.cached)?;
        self.cache_write = add_tokens(self.cache_write, tokens.cache_write)?;
        self.input_known &= tokens.input_reported != Some(false);
        self.output_known &= tokens.output_reported != Some(false);
        self.cached_known &= tokens.cached_reported != Some(false);
        self.cache_write_known &= tokens.reported_cache_write().is_some();
        self.incomplete += u64::from(!tokens.complete());
        self.count += 1;
        if let Some(cost) = &record.cost {
            let cost = Decimal::from_str_exact(cost).map_err(|_| "本机估算费用无效。")?;
            self.amount = self
                .amount
                .checked_add(cost)
                .ok_or("估算费用合计超出范围。")?;
            self.priced += 1;
        }
        Ok(())
    }
}

/// Input is the deduplicated, priced local scan. Remote partitions never enter this function.
pub fn aggregate_months(
    records: &[UsageRecord],
) -> Result<BTreeMap<String, Vec<MinuteUsage>>, String> {
    let mut minutes = BTreeMap::new();
    for record in records {
        let service = match record.service.as_str() {
            "codex" => Service::Codex,
            "antigravity" => Service::Antigravity,
            _ => continue,
        };
        let minute = ((record.date / 60.0).floor() * 60.0) as i64;
        let model = match record.model.as_str() {
            "" | "未知模型" => "unknown",
            model => model,
        };
        let row = minutes
            .entry((minute, service, model))
            .or_insert_with(|| MinuteUsage {
                minute,
                service,
                model: model.to_owned(),
                input: 0,
                output: 0,
                cached: 0,
                cache_write: 0,
                input_known: true,
                output_known: true,
                cached_known: true,
                cache_write_known: true,
                incomplete: 0,
                count: 0,
                priced: 0,
                amount: Decimal::ZERO,
            });
        row.add(record)?;
    }
    let mut months: BTreeMap<String, Vec<MinuteUsage>> = BTreeMap::new();
    for row in minutes.into_values() {
        let date = DateTime::from_timestamp(row.minute, 0)
            .filter(|date| (0..=9999).contains(&date.year()))
            .ok_or("用量时间不在可同步的年月范围内。")?;
        months
            .entry(format!("{:04}-{:02}", date.year(), date.month()))
            .or_default()
            .push(row);
    }
    Ok(months)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MonthPartition {
    pub schema_version: u32,
    pub device_id: String,
    pub month: String,
    pub revision: u64,
    pub generated_at: i64,
    pub rows: Vec<MinuteUsage>,
}

pub fn valid_device_id(id: &str) -> bool {
    crate::usage::is_uuid(id) && !id.bytes().any(|b| b.is_ascii_uppercase())
}

fn month_start(month: &str) -> Option<NaiveDate> {
    let (year, month) = month.split_once('-')?;
    if year.len() != 4
        || month.len() != 2
        || !year
            .bytes()
            .chain(month.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    NaiveDate::from_ymd_opt(year.parse().ok()?, month.parse().ok()?, 1)
}

pub fn valid_month(month: &str) -> bool {
    month_start(month).is_some()
}

impl MonthPartition {
    /// A revision replaces all previous rows for this device and month, including with an empty list.
    pub fn from_bytes(bytes: &[u8], device_id: &str, month: &str) -> Result<Self, String> {
        let partition: Self = serde_json::from_slice(bytes).map_err(|_| "同步文件格式无效。")?;
        let start = month_start(month).ok_or("同步文件月份无效。")?;
        if partition.schema_version != 1
            || partition.device_id != device_id
            || partition.month != month
            || !valid_device_id(device_id)
            || partition.revision == 0
            || DateTime::from_timestamp(partition.generated_at, 0).is_none()
        {
            return Err("同步文件版本、来源或日期无效。".into());
        }
        let end = start + Months::new(1);
        let seconds = start.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp()
            ..end.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp();
        let mut keys = BTreeSet::new();
        for row in &partition.rows {
            if row.minute % 60 != 0
                || !seconds.contains(&row.minute)
                || row.model.trim().is_empty()
                || !keys.insert((row.minute, row.service, &row.model))
                || row.count == 0
                || row.priced > row.count
                || row.incomplete > row.count - row.priced
                || (row.incomplete == 0)
                    != (row.input_known && row.output_known && row.cached_known)
                || row.amount < Decimal::ZERO
                || (row.priced == 0 && !row.amount.is_zero())
            {
                return Err("同步文件包含无效的分钟汇总。".into());
            }
        }
        Ok(partition)
    }
}
