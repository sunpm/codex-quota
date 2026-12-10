// Cost semantics adapted from farion1231/cc-switch (MIT).
// Copyright (c) 2025 Jason Young. See Resources/ThirdPartyNotices/cc-switch-LICENSE.txt.
use crate::UsageRecord;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, str::FromStr};

pub const BUNDLED_PRICE_DATE: &str = "2026-12-10";

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TokenRates {
    pub input: Option<Decimal>,
    pub output: Option<Decimal>,
    pub cached: Option<Decimal>,
    pub cache_write: Option<Decimal>,
    pub cache_write_long: Option<Decimal>,
}

impl TokenRates {
    pub fn is_valid(&self) -> bool {
        [
            self.input,
            self.output,
            self.cached,
            self.cache_write,
            self.cache_write_long,
        ]
        .iter()
        .all(|price| {
            price.is_none_or(|v| v >= Decimal::ZERO && v < Decimal::from(1_000_000_000u64))
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModelPricing {
    pub service: String,
    pub model: String,
    pub rates: TokenRates,
    pub context_threshold: Option<u64>,
    pub long_context_rates: Option<TokenRates>,
    pub fast_multiplier: Option<Decimal>,
    pub ultrafast_multiplier: Option<Decimal>,
}

impl ModelPricing {
    pub fn key(&self) -> String {
        format!("{}:{}", self.service, self.model.to_lowercase())
    }
    pub fn is_valid(&self) -> bool {
        !self.model.trim().is_empty()
            && self.rates.is_valid()
            && self
                .long_context_rates
                .as_ref()
                .is_none_or(TokenRates::is_valid)
            && self
                .context_threshold
                .is_none_or(|v| v > 0 && v < 100_000_000)
            && [self.fast_multiplier, self.ultrafast_multiplier]
                .iter()
                .all(|value| value.is_none_or(|v| v > Decimal::ZERO && v < Decimal::from(1000u32)))
    }
    pub fn cost(&self, record: &UsageRecord) -> Option<Decimal> {
        cost_breakdown(record, Some(self)).total
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CostComponent {
    pub kind: &'static str,
    pub tokens: u64,
    pub rate: Option<Decimal>,
    pub amount: Option<Decimal>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CostBreakdown {
    pub pricing_model: Option<String>,
    pub long_context: bool,
    pub context_threshold: Option<u64>,
    pub multiplier: Option<Decimal>,
    pub components: Vec<CostComponent>,
    pub total: Option<Decimal>,
    pub unpriced_reason: Option<UnpricedReason>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UnpricedReason {
    UnknownModel,
    MissingTokens,
    UnknownCacheDuration,
    UnsupportedTier,
    MissingRates,
    MissingLongContextRates,
    MissingMultiplier,
}

fn cost_breakdown(record: &UsageRecord, price: Option<&ModelPricing>) -> CostBreakdown {
    let unknown_model = matches!(record.model.trim(), "" | "unknown" | "未知模型");
    let price = price.filter(|price| record.service == price.service && !unknown_model);
    let incoming = record.tokens.input + record.tokens.cached + record.tokens.cache_write;
    let threshold = price.and_then(|price| price.context_threshold);
    let long_context = threshold.is_some_and(|threshold| incoming > threshold);
    let rates = price.and_then(|price| {
        if long_context {
            price.long_context_rates.as_ref()
        } else {
            Some(&price.rates)
        }
    });
    let multiplier = if record.service == "antigravity" {
        Ok(Decimal::ONE)
    } else {
        match record.service_tier.as_str() {
            "standard" | "default" | "auto" => Ok(Decimal::ONE),
            "fast" | "priority" => price
                .and_then(|price| price.fast_multiplier)
                .ok_or(UnpricedReason::MissingMultiplier),
            "ultrafast" => price
                .and_then(|price| price.ultrafast_multiplier)
                .ok_or(UnpricedReason::MissingMultiplier),
            _ => Err(UnpricedReason::UnsupportedTier),
        }
    };
    let parts = [
        (
            "input",
            record.tokens.input,
            rates.and_then(|rates| rates.input),
        ),
        (
            "output",
            record.tokens.output,
            rates.and_then(|rates| rates.output),
        ),
        (
            "cached",
            record.tokens.cached,
            rates.and_then(|rates| rates.cached),
        ),
        (
            "cacheWrite",
            record.tokens.cache_write - record.tokens.cache_write_long,
            rates.and_then(|rates| rates.cache_write),
        ),
        (
            "cacheWriteLong",
            record.tokens.cache_write_long,
            rates.and_then(|rates| rates.cache_write_long),
        ),
    ];
    let mut components: Vec<_> = parts
        .into_iter()
        .map(|(kind, tokens, rate)| CostComponent {
            kind,
            tokens,
            rate,
            amount: if tokens == 0 {
                Some(Decimal::ZERO)
            } else {
                rate.map(|rate| Decimal::from(tokens) * rate / Decimal::from(1_000_000u64))
            },
        })
        .collect();
    // Preserve the existing order: sum Decimal components, then apply the tier multiplier.
    let base_total: Option<Decimal> = components.iter().map(|component| component.amount).sum();
    let cost = if unknown_model {
        Err(UnpricedReason::UnknownModel)
    } else if !record.tokens.complete() {
        Err(UnpricedReason::MissingTokens)
    } else if record.service == "antigravity" && record.tokens.cache_write > 0 {
        Err(UnpricedReason::UnknownCacheDuration)
    } else {
        multiplier.and_then(|multiplier| {
            base_total
                .filter(|_| components.iter().any(|part| part.rate.is_some()))
                .map(|total| total * multiplier)
                .ok_or(if long_context {
                    UnpricedReason::MissingLongContextRates
                } else {
                    UnpricedReason::MissingRates
                })
        })
    };
    let multiplier = multiplier.ok();
    for component in &mut components {
        let reported = match component.kind {
            "input" => record.tokens.input_reported != Some(false),
            "output" => record.tokens.output_reported != Some(false),
            "cached" => record.tokens.cached_reported != Some(false),
            "cacheWrite" | "cacheWriteLong" => record.tokens.reported_cache_write().is_some(),
            _ => true,
        };
        let known_ttl = record.service != "antigravity"
            || !matches!(component.kind, "cacheWrite" | "cacheWriteLong")
            || component.tokens == 0;
        if !known_ttl {
            component.rate = None;
        }
        component.amount = component
            .amount
            .filter(|_| reported && known_ttl)
            .zip(multiplier)
            .map(|(amount, multiplier)| amount * multiplier);
    }
    CostBreakdown {
        pricing_model: price.map(|price| price.model.clone()),
        long_context,
        context_threshold: threshold,
        multiplier,
        components,
        total: cost.ok(),
        unpriced_reason: cost.err(),
    }
}

pub fn price_record_breakdown(
    record: &UsageRecord,
    prices: &BTreeMap<String, ModelPricing>,
) -> CostBreakdown {
    cost_breakdown(record, lookup_price(&record.service, &record.model, prices))
}

pub fn price_record(
    record: &UsageRecord,
    prices: &BTreeMap<String, ModelPricing>,
) -> Option<Decimal> {
    price_record_breakdown(record, prices).total
}

pub fn lookup_price<'a>(
    service: &str,
    model: &str,
    prices: &'a BTreeMap<String, ModelPricing>,
) -> Option<&'a ModelPricing> {
    if !["codex", "antigravity"].contains(&service) {
        return None;
    }
    let raw = model.trim().to_lowercase();
    if let Some(price) = prices.get(&format!("{service}:{raw}")) {
        return Some(price);
    }
    let mut name = raw
        .strip_prefix("openai/")
        .or_else(|| {
            (service == "antigravity")
                .then(|| {
                    raw.strip_prefix("google/")
                        .or_else(|| raw.strip_prefix("anthropic/"))
                })
                .flatten()
        })
        .unwrap_or(&raw);
    if let Some(price) = prices.get(&format!("{service}:{name}")) {
        return Some(price);
    }
    for length in [9, 10, 11] {
        if name.len() < length {
            continue;
        }
        let Some(suffix) = name.get(name.len() - length..) else {
            continue;
        };
        let Some(date) = suffix.strip_prefix('-') else {
            continue;
        };
        let valid = match date.len() {
            8 => date.bytes().all(|b| b.is_ascii_digit()),
            9 => [4, 6].into_iter().any(|separator| {
                date.bytes().enumerate().all(|(i, b)| {
                    if i == separator {
                        b == b'-'
                    } else {
                        b.is_ascii_digit()
                    }
                })
            }),
            10 => date.bytes().enumerate().all(|(i, b)| {
                if i == 4 || i == 7 {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            }),
            _ => false,
        };
        if valid {
            name = &name[..name.len() - length];
            if let Some(price) = prices.get(&format!("{service}:{name}")) {
                return Some(price);
            }
            break;
        }
    }
    if service != "antigravity" {
        return None;
    }
    antigravity_price(name, prices)
}

fn antigravity_price<'a>(
    name: &str,
    prices: &'a BTreeMap<String, ModelPricing>,
) -> Option<&'a ModelPricing> {
    let find = |id: &str| prices.get(&format!("antigravity:{id}"));
    let id = crate::antigravity_usage::model_id(name);
    if let Some(price) = find(&id) {
        return Some(price);
    }
    if id.starts_with("claude-") {
        return id.strip_suffix("-thinking").and_then(find);
    }
    if matches!(
        id.as_str(),
        "gemini-flash-worker-agy" | "gemini-4-hydrogen-orchestrator"
    ) {
        return find("gemini-4-hydrogen");
    }
    let base = match id.rsplit_once('-') {
        Some((model, "high" | "medium" | "low" | "xhigh")) => model,
        _ => id.as_str(),
    };
    match base {
        "gemini-4-carbon" | "gemini-4-argon" | "gemini-4-neon" | "gemini-4-hydrogen" => find(base),
        "gemini-4-hydrogen-tiered" => find(base).or_else(|| find("gemini-4-hydrogen")),
        _ => {
            let flash = base.strip_suffix("-tiered").unwrap_or(base);
            let version = flash.strip_prefix("gemini-")?.strip_suffix("-flash")?;
            if version
                .split('.')
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
            {
                return find(base).or_else(|| find(flash));
            }
            None
        }
    }
}

pub fn decode_catalog(data: &[u8]) -> Result<BTreeMap<String, ModelPricing>, String> {
    let root: Value = serde_json::from_slice(data).map_err(|_| "价格数据无效，已保留原有价格。")?;
    root.pointer("/openai/models")
        .and_then(Value::as_object)
        .filter(|models| !models.is_empty())
        .ok_or("价格数据无效，已保留原有价格。")?;
    let mut result = BTreeMap::new();
    for (provider, service) in [
        ("openai", "codex"),
        ("google", "antigravity"),
        ("anthropic", "antigravity"),
        ("openai", "antigravity"),
    ] {
        let Some(models) = root
            .get(provider)
            .and_then(|v| v.get("models"))
            .and_then(Value::as_object)
        else {
            continue;
        };
        for (name, model) in models {
            let Some(cost) = model.get("cost").filter(|v| v.is_object()) else {
                continue;
            };
            if model
                .pointer("/modalities/output")
                .is_some_and(|output| output != &serde_json::json!(["text"]))
            {
                continue;
            }
            let rates = decode_rates(cost);
            if rates.input.is_none() || rates.output.is_none() {
                continue;
            }
            let mut price = ModelPricing {
                service: service.into(),
                model: name.clone(),
                rates,
                context_threshold: None,
                long_context_rates: None,
                fast_multiplier: None,
                ultrafast_multiplier: None,
            };
            let context = cost
                .get("tiers")
                .and_then(Value::as_array)
                .and_then(|tiers| {
                    tiers.iter().find(|tier| {
                        tier.pointer("/tier/type").and_then(Value::as_str) == Some("context")
                    })
                });
            if let Some((context, threshold)) = context.and_then(|v| {
                v.pointer("/tier/size")
                    .and_then(Value::as_u64)
                    .filter(|n| *n > 0)
                    .map(|n| (v, n))
            }) {
                price.context_threshold = Some(threshold);
                price.long_context_rates = Some(decode_rates(context));
            } else if let Some(long) = cost.get("context_over_200k").filter(|v| v.is_object()) {
                price.context_threshold = Some(200_000);
                price.long_context_rates = Some(decode_rates(long));
            }
            if price.is_valid() {
                result.insert(price.key(), price);
            }
        }
    }
    if result.is_empty() {
        return Err("价格数据无效，已保留原有价格。".into());
    }
    Ok(result)
}

fn decode_rates(value: &Value) -> TokenRates {
    let rate = |key| {
        value
            .get(key)
            .and_then(Value::as_number)
            .and_then(|n| Decimal::from_str(&n.to_string()).ok())
            .filter(|n| *n >= Decimal::ZERO && *n < Decimal::from(1_000_000_000u64))
    };
    let write = rate("cache_write");
    TokenRates {
        input: rate("input"),
        output: rate("output"),
        cached: rate("cache_read"),
        cache_write: write,
        cache_write_long: rate("cache_write_long"),
    }
}

pub fn bundled_prices() -> BTreeMap<String, ModelPricing> {
    // Retain the older catalog for historical models absent from current official pages.
    let mut prices =
        decode_catalog(include_bytes!("pricing-catalog.json")).expect("legacy model price catalog");
    prices.extend(official_prices());
    prices
}

pub fn official_prices() -> BTreeMap<String, ModelPricing> {
    serde_json::from_slice(include_bytes!("official-pricing.json"))
        .expect("official model price catalog")
}
