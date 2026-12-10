use quota_core::{Decimal, UsageRecord};
use serde::Serialize;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub(super) tokens: u64,
    pub(super) count: usize,
    pub(super) priced: usize,
    unpriced: usize,
    pub(super) amount: Decimal,
    pub(super) hit_rate: Option<f64>,
    incomplete: usize,
    #[serde(skip)]
    incoming: u64,
    #[serde(skip)]
    cached: u64,
}

impl Summary {
    pub(super) fn add(&mut self, record: &UsageRecord, cost: Option<Decimal>) {
        let tokens = &record.tokens;
        self.tokens += tokens.total();
        self.count += 1;
        self.incomplete += usize::from(!tokens.complete());
        self.incoming += tokens.input + tokens.cached + tokens.cache_write;
        self.cached += tokens.cached;
        self.hit_rate = (self.incomplete == 0 && self.incoming > 0)
            .then(|| self.cached as f64 / self.incoming as f64);
        if let Some(cost) = cost {
            self.priced += 1;
            self.amount += cost;
        } else {
            self.unpriced += 1;
        }
    }
}

pub fn today(
    records: &[Arc<UsageRecord>],
    costs: &[Option<Decimal>],
    service: &str,
    from: f64,
    now: f64,
) -> Summary {
    let mut summary = Summary::default();
    let start = records.partition_point(|record| record.date < from);
    for (record, cost) in records[start..].iter().zip(&costs[start..]) {
        if record.date > now {
            break;
        }
        if service == "all" || record.service == service {
            summary.add(record, *cost);
        }
    }
    summary
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraySummary {
    last24h: Summary,
    last30d: Summary,
    total: Summary,
    days: Vec<Summary>,
}

pub fn tray(
    records: &[Arc<UsageRecord>],
    costs: &[Option<Decimal>],
    service: &str,
    starts: &[f64],
    now: f64,
) -> TraySummary {
    let mut result = TraySummary {
        last24h: Summary::default(),
        last30d: Summary::default(),
        total: Summary::default(),
        days: starts.iter().map(|_| Summary::default()).collect(),
    };
    // 前端提供当地午夜时间戳，夏令时切换日不一定有 24 小时。
    let from = starts[starts.len() - 30];
    let mut day = 0;
    for (record, cost) in records.iter().zip(costs) {
        if record.date > now {
            break;
        }
        if record.service != service {
            continue;
        }
        result.total.add(record, *cost);
        if record.date >= now - 86_400.0 {
            result.last24h.add(record, *cost);
        }
        if record.date >= from {
            result.last30d.add(record, *cost);
        }
        while day < starts.len() && starts[day] <= record.date {
            day += 1;
        }
        if day > 0 {
            result.days[day - 1].add(record, *cost);
        }
    }
    result
}

#[derive(Default, Serialize)]
pub struct ModelUsage {
    count: usize,
    unpriced: usize,
}

pub fn models(
    records: &[Arc<UsageRecord>],
    costs: &[Option<Decimal>],
    service: &str,
) -> BTreeMap<String, ModelUsage> {
    let mut by_name = BTreeMap::<&str, ModelUsage>::new();
    for (record, cost) in records.iter().zip(costs) {
        if record.service == service {
            let usage = by_name.entry(&record.model).or_default();
            usage.count += 1;
            usage.unpriced += usize::from(cost.is_none());
        }
    }
    let mut result = BTreeMap::<String, ModelUsage>::new();
    for (name, usage) in by_name {
        let total = result.entry(name.to_lowercase()).or_default();
        total.count += usage.count;
        total.unpriced += usage.unpriced;
    }
    result
}
