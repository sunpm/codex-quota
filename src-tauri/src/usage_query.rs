use crate::{controller, state::UsageDetails, usage_summary::Summary};
use quota_core::{Decimal, UsageRecord};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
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
}

#[derive(Deserialize, Copy, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Group {
    Record,
    Session,
    Project,
    Model,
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

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Total {
    #[serde(flatten)]
    summary: Summary,
    input: u64,
    output: u64,
    cached: u64,
    cache_write: u64,
    input_known: bool,
    output_known: bool,
    cached_known: bool,
    cache_write_known: bool,
    sessions: usize,
}

impl Total {
    fn add(&mut self, record: &UsageRecord, cost: Option<Decimal>) {
        let t = &record.tokens;
        let first = self.summary.count == 0;
        self.input_known = (first || self.input_known) && t.input_reported != Some(false);
        self.output_known = (first || self.output_known) && t.output_reported != Some(false);
        self.cached_known = (first || self.cached_known) && t.cached_reported != Some(false);
        self.cache_write_known =
            (first || self.cache_write_known) && t.reported_cache_write().is_some();
        self.input += t.input;
        self.output += t.output;
        self.cached += t.cached;
        self.cache_write += t.cache_write;
        self.summary.add(record, cost);
    }
}

#[derive(Serialize)]
struct Row {
    #[serde(flatten)]
    record: Arc<UsageRecord>,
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
    tiers: BTreeMap<&'static str, Total>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    total: Total,
    models: BTreeSet<String>,
    group_count: usize,
    groups: Vec<GroupRow>,
    records: Vec<Row>,
    metadata: Metadata,
    context: Option<Context>,
}

fn project<'a>(data: &'a UsageDetails, r: &'a UsageRecord) -> &'a str {
    data.project_roots.get(&r.project).unwrap_or(&r.project)
}

fn group_value<'a>(data: &'a UsageDetails, r: &'a UsageRecord, kind: Group) -> &'a str {
    match kind {
        Group::Session => &r.session,
        Group::Project => project(data, r),
        Group::Model => &r.model,
        Group::Record => &r.id,
    }
}

impl Filter {
    fn service_matches(&self, r: &UsageRecord) -> bool {
        r.date <= self.now && (self.service == "all" || r.service == self.service)
    }

    fn in_range(&self, r: &UsageRecord) -> bool {
        r.date >= self.from && r.date < self.to && (self.model == "all" || r.model == self.model)
    }

    fn model_name<'a>(&'a self, r: &'a UsageRecord) -> &'a str {
        if matches!(r.model.as_str(), "unknown" | "未知模型") {
            &self.unknown_model
        } else {
            &r.model
        }
    }

    fn matches_search(&self, data: &UsageDetails, r: &UsageRecord, group: Group) -> bool {
        if self.search.is_empty() {
            return true;
        }
        let root = project(data, r);
        let title = if r.service == "codex" {
            data.session_titles.get(&r.session).map(String::as_str)
        } else {
            None
        };
        let text = if group == Group::Record {
            format!(
                "{} {} {} {} {} {} {} {} {}",
                title.unwrap_or_default(),
                r.service,
                r.service,
                r.session,
                r.id,
                r.project,
                data.project_roots
                    .get(&r.project)
                    .map_or("", String::as_str),
                r.model,
                self.model_name(r)
            )
        } else {
            let base = root
                .rsplit(['/', '\\'])
                .find(|p| !p.is_empty())
                .unwrap_or(&self.unknown_project);
            let name = if group == Group::Session {
                title.filter(|s| !s.is_empty()).unwrap_or(base)
            } else {
                base
            };
            format!(
                "{name} {}:{} {root}",
                r.service,
                group_value(data, r, group)
            )
        };
        text.to_lowercase().contains(&self.search)
    }

    pub(super) fn export_rows<'a>(
        &'a self,
        data: &'a UsageDetails,
    ) -> impl Iterator<Item = (&'a UsageRecord, Option<Decimal>)> {
        data.records
            .iter()
            .zip(data.costs.iter())
            .filter_map(move |(r, cost)| {
                (self.service_matches(r)
                    && self.in_range(r)
                    && self.matches_search(data, r, Group::Record))
                .then_some((r.as_ref(), *cost))
            })
    }
}

pub(super) fn tier(r: &UsageRecord) -> &'static str {
    match r.service_tier.to_ascii_lowercase().as_str() {
        "standard" | "default" | "auto" => "Standard",
        "fast" | "priority" => "Fast",
        "ultrafast" => "Ultrafast",
        _ => "unknown",
    }
}

fn compare<T: PartialOrd>(a: Option<T>, b: Option<T>, descending: bool) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => {
            let order = a.partial_cmp(&b).unwrap_or(Ordering::Equal);
            if descending {
                order.reverse()
            } else {
                order
            }
        }
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        _ => Ordering::Equal,
    }
}

fn record_value(r: &UsageRecord, sort: Sort) -> Option<f64> {
    let t = &r.tokens;
    match sort {
        Sort::Input => (t.input_reported != Some(false)).then_some(t.input as f64),
        Sort::Output => (t.output_reported != Some(false)).then_some(t.output as f64),
        Sort::Cached => (t.cached_reported != Some(false)).then_some(t.cached as f64),
        Sort::CacheWrite => t.reported_cache_write().map(|n| n as f64),
        Sort::Speed => r
            .estimated_output_tokens_per_second()
            .filter(|_| t.output_reported != Some(false)),
        Sort::FirstToken => r.estimated_first_token,
        _ => Some(r.date),
    }
}

fn page(data: &UsageDetails, q: PageQuery) -> Page {
    let mut result = Page::default();
    let mut sessions = HashSet::new();
    let mut indices = Vec::new();
    let mut groups = HashMap::new();
    let filter = &q.filter;
    let scope = q
        .scope
        .as_ref()
        .and_then(|s| s.key.split_once(':').map(|key| (s.kind, key)));
    if scope.is_some() {
        result.context = Some(Context::default());
    }
    let row = |i: usize| Row {
        record: data.records[i].clone(),
        cost: data.costs[i],
    };
    let mut models = BTreeSet::new();
    for (i, r) in data.records.iter().enumerate() {
        if !filter.service_matches(r) {
            continue;
        }
        models.insert(&r.model);
        if !filter.in_range(r) {
            continue;
        }
        if let Some((kind, (service, value))) = scope {
            if service != r.service || value != group_value(data, r, kind) {
                continue;
            }
        }
        let cost = data.costs[i];
        if q.group == Group::Record {
            if !filter.matches_search(data, r, q.group) {
                continue;
            }
            indices.push(i);
            if let Some(ctx) = &mut result.context {
                ctx.sessions.insert(r.session.clone());
                if !r.project.is_empty() && ctx.directories.insert(r.project.clone()) {
                    result.metadata.include(data, r);
                }
                ctx.tiers.entry(tier(r)).or_default().add(r, cost);
            }
        } else {
            let value = group_value(data, r, q.group);
            let group = groups.entry((&r.service, value)).or_insert_with(|| {
                filter.matches_search(data, r, q.group).then(|| GroupRow {
                    key: format!("{}:{value}", r.service),
                    first: row(i),
                    last: r.date,
                    total: Total::default(),
                })
            });
            let Some(group) = group else { continue };
            group.total.add(r, cost);
            group.last = r.date;
        }
        sessions.insert((&r.service, &r.session));
        result.total.add(r, cost);
    }
    result.total.sessions = sessions.len();
    result.models = models.into_iter().cloned().collect();
    let size = q.page_size.clamp(1, 100);
    let offset = q.page.saturating_sub(1).saturating_mul(size);
    let desc = q.descending;
    if q.group == Group::Record {
        indices.sort_unstable_by(|&i, &j| {
            let (a, b) = (&data.records[i], &data.records[j]);
            let order = if matches!(q.sort, Sort::Cost) {
                compare(data.costs[i], data.costs[j], desc)
            } else {
                compare(record_value(a, q.sort), record_value(b, q.sort), desc)
            };
            order.then_with(|| a.id.cmp(&b.id))
        });
        result.records = indices
            .into_iter()
            .skip(offset)
            .take(size)
            .map(row)
            .collect();
        for item in &result.records {
            result.metadata.include(data, &item.record);
        }
    } else {
        let mut rows: Vec<_> = groups.into_values().flatten().collect();
        rows.sort_unstable_by(|a, b| {
            let (x, y) = (&a.total.summary, &b.total.summary);
            match q.sort {
                Sort::Last => compare(Some(a.last), Some(b.last), desc),
                Sort::Count => compare(Some(x.count), Some(y.count), desc),
                Sort::Cost => compare(
                    (x.priced > 0).then_some(x.amount),
                    (y.priced > 0).then_some(y.amount),
                    desc,
                ),
                Sort::HitRate => compare(x.hit_rate, y.hit_rate, desc),
                _ => compare(Some(x.tokens), Some(y.tokens), desc),
            }
            .then_with(|| a.key.cmp(&b.key))
        });
        result.group_count = rows.len();
        result.groups = rows.into_iter().skip(offset).take(size).collect();
        for group in &result.groups {
            result.metadata.include(data, &group.first.record);
        }
    }
    result
}

#[tauri::command]
pub async fn get_usage_page(app: AppHandle, query: PageQuery) -> Result<Page, String> {
    let data = controller(&app).store.lock().unwrap().usage_details.clone();
    tauri::async_runtime::spawn_blocking(move || page(&data, query))
        .await
        .map_err(|e| e.to_string())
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
    let (records, costs) = crate::usage_data(&controller(&app).store.lock().unwrap());
    tauri::async_runtime::spawn_blocking(move || {
        let mut result = Overview {
            previous: Summary::default(),
            buckets: BTreeMap::new(),
            activity: days.iter().map(|_| Summary::default()).collect(),
            has_history: false,
        };
        let mut day = 0;
        let mut index = 0;
        for (r, &cost) in records.iter().zip(costs.iter()) {
            if !filter.service_matches(r) || (filter.model != "all" && r.model != filter.model) {
                continue;
            }
            result.has_history = true;
            while day < days.len() && days[day] <= r.date {
                day += 1;
            }
            if day > 0 {
                result.activity[day - 1].add(r, cost);
            }
            if previous.is_some_and(|[from, to]| r.date >= from && r.date < to) {
                result.previous.add(r, cost);
            }
            if r.date < filter.from || r.date >= filter.to {
                continue;
            }
            while index < starts.len() && starts[index] <= r.date {
                index += 1;
            }
            if index == 0 {
                continue;
            }
            let bucket = result.buckets.entry(index - 1).or_default();
            bucket.total.add(r, cost);
            if r.service == "codex" {
                bucket.codex.add(r, cost);
            } else {
                bucket.antigravity.add(r, cost);
            }
            if filter.model == "all" {
                let model = match bucket
                    .models
                    .iter_mut()
                    .find(|m| m.name == r.model && m.service == r.service)
                {
                    Some(m) => m,
                    None => {
                        bucket.models.push(ModelTotal {
                            name: r.model.clone(),
                            service: r.service.clone(),
                            total: Summary::default(),
                        });
                        bucket.models.last_mut().unwrap()
                    }
                };
                model.total.add(r, cost);
            }
        }
        result
    })
    .await
    .map_err(|e| e.to_string())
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
    let data = controller(&app).store.lock().unwrap().usage_details.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut result = Session::default();
        let Some((service, root)) = key.split_once(':') else {
            return result;
        };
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
        for (r, &cost) in data.records.iter().zip(data.costs.iter()) {
            if r.service == service
                && filter.service_matches(r)
                && filter.in_range(r)
                && threads.contains(r.session.as_str())
            {
                result.metadata.include(&data, r);
                result.records.push(Row {
                    record: r.clone(),
                    cost,
                });
            }
        }
        result
    })
    .await
    .map_err(|e| e.to_string())
}
