use crate::{ModelPricing, TokenRates};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use std::{collections::BTreeMap, str::FromStr};

pub const OFFICIAL_PRICE_SOURCES: [(&str, &str); 2] = [
    (
        "openai",
        "https://developers.openai.com/api/docs/pricing.md",
    ),
    ("google", "https://ai.google.dev/gemini-api/docs/pricing"),
];

pub fn decode_official_prices(
    provider: &str,
    text: &str,
    date: NaiveDate,
) -> Result<BTreeMap<String, ModelPricing>, String> {
    let mut prices = BTreeMap::new();
    let invalid_format = || format!("{provider} 官方价格格式已变化，已保留原有价格。");
    match provider {
        "openai" => {
            // Each speed ends at the next pricing heading. Batch can follow Fast and Ultrafast.
            let standard = section(text, "### Standard pricing data", "\n### ").ok_or_else(invalid_format)?;
            let fast = section(text, "### Fast pricing data", "\n### ").ok_or_else(invalid_format)?;
            let ultrafast = section(text, "### Ultrafast pricing data", "\n### ").ok_or_else(invalid_format)?;
            let (codex_standard, codex_fast) = text
                .split_once("Specialized models")
                .and_then(|(_, tables)| tables.split_once("\nFast\n"))
                .ok_or("缺少 OpenAI 专用模型价格。")?;
            for price in openai_rows(standard).chain(codex_rows(codex_standard)) {
                prices.insert(price.key(), price);
            }
            for (tier, is_ultrafast) in openai_rows(fast)
                .chain(codex_rows(codex_fast))
                .map(|price| (price, false))
                .chain(openai_rows(ultrafast).map(|price| (price, true)))
            {
                let Some(base) = prices.get_mut(&tier.key()) else {
                    continue;
                };
                let factor = tier
                    .rates
                    .input
                    .zip(base.rates.input)
                    .filter(|(_, input)| *input > Decimal::ZERO)
                    .map(|(rate, input)| rate / input)
                    .filter(|factor| {
                        same_multiplier(&base.rates, &tier.rates, *factor)
                            && match (&base.long_context_rates, &tier.long_context_rates) {
                                (Some(base), Some(tier)) => same_multiplier(base, tier, *factor),
                                (None, None) => true,
                                _ => false,
                            }
                    });
                if is_ultrafast {
                    base.ultrafast_multiplier = factor;
                } else {
                    base.fast_multiplier = factor;
                }
            }
            let antigravity: Vec<_> = prices
                .values()
                .cloned()
                .map(|mut price| {
                    price.service = "antigravity".into();
                    price.fast_multiplier = None;
                    price.ultrafast_multiplier = None;
                    price
                })
                .collect();
            prices.extend(antigravity.into_iter().map(|price| (price.key(), price)));
        }
        "google" => {
            // Only text-generation models with the documented Standard paid tier.
            for model in [
                "gemini-4-carbon",
                "gemini-4-neon",
                "gemini-4-hydrogen",
                "gemini-4-argon",
                "gemini-3.8-flash",
                "gemini-3.6-flash",
                "gemini-3.5-flash-lite",
                "gemini-3.1-flash-lite",
                "gemini-3.1-pro-preview",
                "gemini-3-flash-preview",
                "gemini-2.5-pro",
                "gemini-2.5-flash",
                "gemini-2.5-flash-lite",
            ] {
                let marker = format!("id=\"{model}\"");
                let Some((_, rest)) = text.split_once(&marker) else {
                    continue;
                };
                let model_text = rest.split("\n## ").next().unwrap_or(rest);
                let standard = section(model_text, "{% tab title=\"Standard\" %}", "{% /table %}").ok_or_else(invalid_format)?;
                let input = google_rate(standard, "Input price", date)?;
                let output = google_rate(standard, "Output price", date)?;
                let cached = google_rate(standard, "Context caching price", date)?;
                let mut price = blank_price("antigravity", model);
                price.rates = TokenRates {
                    input: input.0,
                    output: output.0,
                    cached: cached.0,
                    ..Default::default()
                };
                if input.1.is_some() {
                    price.context_threshold = Some(200_000);
                    price.long_context_rates = Some(TokenRates {
                        input: input.1,
                        output: output.1,
                        cached: cached.1,
                        ..Default::default()
                    });
                }
                if model == "gemini-3.1-pro-preview" {
                    let mut customtools = price.clone();
                    customtools.model = "gemini-3.1-pro-preview-customtools".into();
                    prices.insert(customtools.key(), customtools);
                }
                prices.insert(price.key(), price);
            }
        }
        _ => return Err("未知价格来源。".into()),
    }
    if prices.is_empty()
        || prices.values().any(|price| {
            !price.is_valid() || price.rates.input.is_none() || price.rates.output.is_none()
        })
    {
        return Err(invalid_format());
    }
    Ok(prices)
}

fn blank_price(service: &str, model: &str) -> ModelPricing {
    ModelPricing {
        service: service.into(),
        model: model.into(),
        rates: TokenRates::default(),
        context_threshold: None,
        long_context_rates: None,
        fast_multiplier: None,
        ultrafast_multiplier: None,
    }
}

fn section<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(start)?;
    let (value, _) = rest.split_once(end)?;
    Some(value)
}

fn table_rows(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines()
        .filter(|line| line.starts_with('|'))
        .map(|line| line.trim_matches('|').split('|').map(str::trim).collect())
}

fn dollar(text: &str) -> Option<Decimal> {
    let value = text.trim().strip_prefix('$')?;
    let end = value
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(value.len());
    Decimal::from_str(&value[..end]).ok()
}

fn openai_rows(text: &str) -> impl Iterator<Item = ModelPricing> + '_ {
    table_rows(text).filter_map(|cells| openai_row(&cells))
}

fn codex_rows(text: &str) -> impl Iterator<Item = ModelPricing> + '_ {
    table_rows(text)
        .filter(|cells| cells[0] == "Codex")
        .filter_map(|cells| openai_row(&cells[1..]))
}

fn openai_row(cells: &[&str]) -> Option<ModelPricing> {
    if ![4, 6, 11].contains(&cells.len())
        || !["gpt-", "o1", "o3", "o4"]
            .iter()
            .any(|prefix| cells[0].starts_with(prefix))
    {
        return None;
    }
    let model = cells[0].split_whitespace().next()?;
    let rates = |row: &[&str]| TokenRates {
        input: dollar(row[0]),
        output: dollar(row[1]),
        cached: dollar(row[2]),
        cache_write: row.get(3).and_then(|value| dollar(value)),
        cache_write_long: row.get(4).and_then(|value| dollar(value)),
    };
    let mut price = blank_price("codex", model);
    price.rates = rates(&cells[1..]);
    if cells.len() == 11 && dollar(cells[6]).is_some() {
        price.context_threshold = Some(272_000);
        price.long_context_rates = Some(rates(&cells[6..]));
    }
    Some(price)
}

fn same_multiplier(base: &TokenRates, tier: &TokenRates, factor: Decimal) -> bool {
    [
        base.input,
        base.output,
        base.cached,
        base.cache_write,
        base.cache_write_long,
    ]
    .into_iter()
    .zip([
        tier.input,
        tier.output,
        tier.cached,
        tier.cache_write,
        tier.cache_write_long,
    ])
    .all(|(base, tier)| base.map(|value| value * factor) == tier)
}

fn google_rate(
    table: &str,
    label: &str,
    date: NaiveDate,
) -> Result<(Option<Decimal>, Option<Decimal>), String> {
    let row = table
        .split("\n  ---")
        .find(|row| row.contains(&format!("* {label}")))
        .ok_or_else(|| format!("Google 官方价格缺少 {label}，已保留原有价格。"))?;
    let cell = row
        .split("\n  * ")
        .nth(3)
        .ok_or("Google 付费价格格式已变化。")?;
    let values: Vec<_> = cell
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('$'))
        .collect();
    let first = values.first().and_then(|value| dollar(value));
    if cell.contains("prompts > 200k") {
        return Ok((first, values.get(1).and_then(|value| dollar(value))));
    }
    for line in &values {
        if let Some((_, start)) = line.split_once(" starting ") {
            let start = NaiveDate::parse_from_str(start.trim_end_matches('.'), "%B %d, %Y")
                .map_err(|_| "Google 促销日期无法识别，已保留原有价格。")?;
            if date >= start {
                return Ok((dollar(line), None));
            }
        }
    }
    Ok((first, None))
}
