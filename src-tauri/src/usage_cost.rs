use crate::query_usage;
use quota_core::{usage_cost, usage_record, CostBreakdown, Decimal};
use rusqlite::{params, OptionalExtension, Row};
use std::collections::{BTreeMap, HashSet};
use tauri::AppHandle;

#[tauri::command]
pub async fn usage_cost_detail(app: AppHandle, record_id: String) -> Result<CostBreakdown, String> {
    query_usage(&app, move |db, _| {
        let record = db
            .query_row(
                "SELECT * FROM usage_records WHERE id=?",
                [record_id],
                usage_record,
            )
            .optional()?;
        let prices = quota_core::usage_prices(db)?;
        Ok(record.map(|r| quota_core::price_record_breakdown(&r, &prices)))
    })
    .await?
    .ok_or_else(|| "这条用量记录已不在当前历史中，请刷新后重试。".into())
}

type CostTotals = BTreeMap<&'static str, Decimal>;

fn add_costs(totals: &mut CostTotals, row: &Row<'_>) -> rusqlite::Result<()> {
    for (i, kind) in ["input", "output", "cached", "cacheWrite"]
        .into_iter()
        .enumerate()
    {
        if let Some(amount) = usage_cost(row, i)? {
            *totals.entry(kind).or_default() += amount;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn usage_cost_totals(
    app: AppHandle,
    record_ids: HashSet<String>,
) -> Result<CostTotals, String> {
    query_usage(&app, move |db, _| {
        let mut totals = CostTotals::new();
        let mut stmt = db.prepare(
            "SELECT cost_input, cost_output, cost_cached, cost_write FROM usage_records
             WHERE id=? AND cost IS NOT NULL",
        )?;
        for id in record_ids {
            stmt.query_row([id], |r| add_costs(&mut totals, r))
                .optional()?;
        }
        Ok(totals)
    })
    .await
}

#[derive(serde::Serialize)]
pub struct UsageCosts {
    total: CostTotals,
    buckets: Vec<CostTotals>,
}

#[tauri::command]
pub async fn usage_cost_buckets(
    app: AppHandle,
    service: Option<String>,
    model: Option<String>,
    from: f64,
    ends: Vec<f64>,
) -> Result<UsageCosts, String> {
    query_usage(&app, move |db, _| {
        let mut buckets = vec![CostTotals::new(); ends.len()];
        let mut stmt = db.prepare(
            "SELECT cost_input, cost_output, cost_cached, cost_write, date FROM usage_records
             WHERE date>=?1 AND date<?2 AND cost IS NOT NULL
               AND (?3 IS NULL OR service=?3) AND (?4 IS NULL OR model=?4)
             ORDER BY date, id",
        )?;
        let mut rows = stmt.query(params![from, ends.last(), service, model])?;
        while let Some(row) = rows.next()? {
            let date: f64 = row.get(4)?;
            let index = ends.partition_point(|end| *end <= date);
            if let Some(bucket) = buckets.get_mut(index) {
                add_costs(bucket, row)?;
            }
        }
        let mut total = CostTotals::new();
        for bucket in &buckets {
            for (&kind, &amount) in bucket {
                *total.entry(kind).or_default() += amount;
            }
        }
        Ok(UsageCosts { total, buckets })
    })
    .await
}
