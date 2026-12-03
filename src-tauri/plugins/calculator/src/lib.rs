//! The Calculator plugin: when the query is a calculation (`2*2`, `2 MiB to B`, `10 usd to rub`),
//! its answer is the first result; running it copies the answer. Evaluation is `fend-core`
//! (arbitrary precision, units); currency rates come from open.er-api.com, fetched only when a
//! calculation needs them, cached on disk and refreshed twice a day.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use fend_core::{Context, ExchangeRateFnV2, ExchangeRateFnV2Options, Interrupt};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use keyflow_macos::pasteboard::{self, Contents};
use keyflow_macos::{http, locale};
use keyflow_plugin::{Action, Card, Command, OPEN, Plugin, ToastKind, command_id, host, now_secs};

pub const ID: &str = "calculator";
/// Icon drawn by the UI (`useIcon`).
const ICON: &str = "builtin:calculator";
/// Longest an evaluation may take (it runs on every keystroke).
const BUDGET: Duration = Duration::from_millis(50);

const RATES_URL: &str = "https://open.er-api.com/v6/latest/USD";
const RATES_MAX_AGE_SECS: u64 = 12 * 60 * 60;
const RATES_TIMEOUT: Duration = Duration::from_secs(10);

/// Exchange rates: units of each currency per 1 USD.
#[derive(Debug, Default, Serialize, Deserialize)]
struct RateTable {
    /// When they were fetched (unix seconds).
    fetched: u64,
    /// When the provider last updated these rates (absent in older caches).
    #[serde(default)]
    updated: Option<u64>,
    rates: HashMap<String, f64>,
}

/// The open.er-api.com response (only what we use).
#[derive(Deserialize)]
struct RatesResponse {
    rates: HashMap<String, f64>,
    #[serde(default)]
    time_last_update_unix: Option<u64>,
}

/// Managed by the plugin: the cached rates and their refresh.
pub struct Rates {
    app: AppHandle,
    file: Option<PathBuf>,
    table: Mutex<Arc<RateTable>>,
    fetching: AtomicBool,
    /// Attempt to replace a legacy cache once, even when its fetch time is still fresh.
    legacy_refresh_attempted: AtomicBool,
}

impl Rates {
    /// Loads `exchange-rates.json` from `dir` (empty if missing).
    pub fn load(app: AppHandle, dir: Option<&Path>) -> Arc<Self> {
        let file = dir.map(|d| d.join("exchange-rates.json"));
        let table = file
            .as_deref()
            .and_then(|f| std::fs::read(f).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Arc::new(Self {
            app,
            file,
            table: Mutex::new(Arc::new(table)),
            fetching: AtomicBool::new(false),
            legacy_refresh_attempted: AtomicBool::new(false),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Arc<RateTable>> {
        match self.table.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Capture one rate table for an evaluation and refresh stale data in the background.
    fn snapshot(self: &Arc<Self>) -> Arc<RateTable> {
        let (snapshot, stale, missing_update_time) = {
            let table = self.lock();
            let stale = now_secs().saturating_sub(table.fetched) > RATES_MAX_AGE_SECS;
            (Arc::clone(&table), stale, table.updated.is_none())
        };
        let refresh_legacy =
            missing_update_time && !self.legacy_refresh_attempted.swap(true, Ordering::SeqCst);
        if (stale || refresh_legacy) && !self.fetching.swap(true, Ordering::SeqCst) {
            let rates = Arc::clone(self);
            std::thread::spawn(move || {
                rates.refresh();
                rates.fetching.store(false, Ordering::SeqCst);
            });
        }
        snapshot
    }

    fn refresh(&self) {
        let Some((body, _)) = http::get(RATES_URL, 1 << 20, RATES_TIMEOUT) else {
            log::warn!("could not fetch exchange rates");
            return;
        };
        let response: RatesResponse = match serde_json::from_slice(&body) {
            Ok(response) => response,
            Err(err) => {
                log::warn!("could not parse exchange rates: {err}");
                return;
            }
        };
        let table = RateTable {
            fetched: now_secs(),
            updated: response.time_last_update_unix.filter(|time| *time > 0),
            rates: response.rates,
        };
        if let Some(file) = &self.file
            && let Err(err) = serde_json::to_vec(&table)
                .map_err(|e| e.to_string())
                .and_then(|json| std::fs::write(file, json).map_err(|e| e.to_string()))
        {
            log::warn!("could not cache exchange rates: {err}");
        }
        *self.lock() = Arc::new(table);
        // The panel re-runs its query, so a conversion typed before the rates arrived shows up.
        host(&self.app).commands_changed();
    }
}

/// Each evaluation retains the exact table used, even if a refresh finishes midway.
#[derive(Default)]
struct UsedRates {
    table: OnceLock<Arc<RateTable>>,
    used: AtomicBool,
}

impl UsedRates {
    fn lookup(&self, currency: &str, snapshot: impl FnOnce() -> Arc<RateTable>) -> Option<f64> {
        let rate = self
            .table
            .get_or_init(snapshot)
            .rates
            .get(currency)
            .copied()?;
        self.used.store(true, Ordering::Relaxed);
        Some(rate)
    }

    fn timestamps(&self) -> (Option<u64>, Option<u64>) {
        if !self.used.load(Ordering::Relaxed) {
            return (None, None);
        }
        let Some(table) = self.table.get() else {
            return (None, None);
        };
        match table.updated {
            Some(updated) => (Some(updated), None),
            None => (None, (table.fetched > 0).then_some(table.fetched)),
        }
    }
}

struct RateHandler {
    rates: Arc<Rates>,
    used: Arc<UsedRates>,
}

impl ExchangeRateFnV2 for RateHandler {
    fn relative_to_base_currency(
        &self,
        currency: &str,
        _options: &ExchangeRateFnV2Options,
    ) -> Result<f64, Box<dyn std::error::Error + Send + Sync + 'static>> {
        self.used
            .lookup(currency, || self.rates.snapshot())
            .ok_or_else(|| format!("no exchange rate for {currency}").into())
    }
}

struct Deadline(Instant);

impl Interrupt for Deadline {
    fn should_interrupt(&self) -> bool {
        Instant::now() > self.0
    }
}

pub struct CalculatorPlugin {
    context: Context,
    rates: Arc<Rates>,
}

impl CalculatorPlugin {
    pub fn new(rates: Arc<Rates>) -> Self {
        Self {
            context: Context::new(),
            rates,
        }
    }

    /// The answer to `query`, if it is a calculation.
    fn answer(&self, query: &str) -> Option<(String, Option<u64>, Option<u64>)> {
        let query = query.trim();
        // Plain words ("safari", "m") would evaluate as units or constants.
        if !query.chars().any(|c| c.is_ascii_digit()) {
            return None;
        }
        let deadline = Deadline(Instant::now() + BUDGET);
        let expression = default_conversion(
            query,
            locale::currency_code().as_deref(),
            locale::is_currency_code,
        )
        .unwrap_or_else(|| group_divisor_units(query));
        let used = Arc::new(UsedRates::default());
        let mut context = self.context.clone();
        context.set_exchange_rate_handler_v2(RateHandler {
            rates: Arc::clone(&self.rates),
            used: Arc::clone(&used),
        });
        let result = fend_core::evaluate_preview_with_interrupt(&expression, &context, &deadline);
        let answer = tidy(result.get_main_result());
        let (updated, fetched) = used.timestamps();
        (!answer.is_empty()).then_some((answer, updated, fetched))
    }
}

/// Add a destination only for a single numeric amount and a recognized unit or currency.
fn default_conversion(
    query: &str,
    regional_currency: Option<&str>,
    is_currency: impl Fn(&str) -> bool,
) -> Option<String> {
    let query = query.trim();
    let unit_start = query
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_alphabetic())
        .last()?
        .0;
    let amount = query[..unit_start].trim();
    let unit = &query[unit_start..];
    if !amount.chars().any(|c| c.is_ascii_digit()) || !amount.parse::<f64>().ok()?.is_finite() {
        return None;
    }
    let target = match unit {
        "m" | "meter" | "meters" | "metre" | "metres" => "ft".to_owned(),
        "ft" | "foot" | "feet" => "m".to_owned(),
        "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => "mi".to_owned(),
        "mi" | "mile" | "miles" => "km".to_owned(),
        _ => {
            let code = unit.to_ascii_uppercase();
            if code.len() != 3 || !is_currency(&code) {
                return None;
            }
            let regional = regional_currency?.to_ascii_uppercase();
            if code == regional {
                if regional == "USD" {
                    "EUR".to_owned()
                } else {
                    "USD".to_owned()
                }
            } else {
                regional
            }
        }
    };
    Some(format!("{query} to {target}"))
}

/// Extract a unit from a single numeric amount without treating expressions as simple amounts.
fn amount_unit(input: &str) -> Option<String> {
    let input = input.trim();
    let (number, unit) = if let Some(symbol) = input
        .chars()
        .next()
        .filter(|c| matches!(c, '$' | '€' | '£' | '₽'))
    {
        (
            input[symbol.len_utf8()..].trim(),
            match symbol {
                '$' => "USD",
                '€' => "EUR",
                '£' => "GBP",
                '₽' => "RUB",
                _ => return None,
            },
        )
    } else {
        let unit_start = input
            .char_indices()
            .rev()
            .take_while(|(_, c)| c.is_alphabetic() || matches!(c, '°' | 'µ' | 'Ω'))
            .last()?
            .0;
        (input[..unit_start].trim(), &input[unit_start..])
    };
    if !number.chars().any(|c| c.is_ascii_digit()) || !number.parse::<f64>().ok()?.is_finite() {
        return None;
    }
    let code = unit.to_ascii_uppercase();
    if code.len() == 3 && locale::is_currency_code(&code) {
        Some(code)
    } else {
        Some(unit.to_owned())
    }
}

/// Only a single input amount, optionally followed by a conversion target, has an input unit.
fn question_unit(query: &str) -> Option<String> {
    let query = query.trim();
    let lowercase = query.to_ascii_lowercase();
    let conversion = lowercase
        .find(" to ")
        .map(|index| (index, 4))
        .or_else(|| lowercase.find(" in ").map(|index| (index, 4)));
    let input = if let Some((index, separator_len)) = conversion {
        let target = query[index + separator_len..].trim();
        if target.is_empty()
            || !target
                .chars()
                .all(|c| c.is_alphabetic() || matches!(c, '°' | 'µ' | 'Ω' | '$' | '€' | '£' | '₽'))
        {
            return None;
        }
        &query[..index]
    } else {
        query
    };
    amount_unit(input)
}

/// Make a numeric divisor and its unit one operand for fend's parser.
fn group_divisor_units(query: &str) -> String {
    let chars: Vec<char> = query.chars().collect();
    let mut result = String::with_capacity(query.len());
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        result.push(ch);
        i += 1;
        if ch != '/' {
            continue;
        }
        let start = i;
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let number_start = i;
        if i < chars.len() && matches!(chars[i], '+' | '-') {
            i += 1;
        }
        let mut has_digit = false;
        while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
            has_digit |= chars[i].is_ascii_digit();
            i += 1;
        }
        if has_digit && i < chars.len() && matches!(chars[i], 'e' | 'E') {
            let mut exponent = i + 1;
            if exponent < chars.len() && matches!(chars[exponent], '+' | '-') {
                exponent += 1;
            }
            let exponent_start = exponent;
            while exponent < chars.len() && chars[exponent].is_ascii_digit() {
                exponent += 1;
            }
            if exponent > exponent_start {
                i = exponent;
            }
        }
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let unit_start = i;
        while i < chars.len()
            && (chars[i].is_alphabetic()
                || matches!(chars[i], '°' | 'µ' | 'Ω' | '$' | '€' | '£' | '¥' | '₽'))
        {
            i += 1;
        }
        let unit: String = chars[unit_start..i].iter().collect();
        let is_unit = has_digit
            && !unit.is_empty()
            && unit != "to"
            && unit != "in"
            && unit != "pi"
            && unit != "e"
            && !chars.get(i).is_some_and(|c| *c == '(');
        if is_unit {
            if chars.get(i) == Some(&'^') {
                let mut end = i + 1;
                if chars.get(end).is_some_and(|c| matches!(c, '+' | '-')) {
                    end += 1;
                }
                let digits = end;
                while chars.get(end).is_some_and(char::is_ascii_digit) {
                    end += 1;
                }
                if end > digits {
                    i = end;
                }
            }
            result.extend(&chars[start..number_start]);
            result.push('(');
            result.extend(&chars[number_start..i]);
            result.push(')');
        } else {
            result.extend(&chars[start..i]);
        }
    }
    result
}

/// fend's answer as shown: no "approx." prefix, money rounded to cents.
fn tidy(answer: &str) -> String {
    let answer = answer.trim();
    let answer = answer.strip_prefix("approx. ").unwrap_or(answer);
    let start = answer.find(|c: char| c.is_ascii_digit() || c == '-');
    let Some(start) = start else {
        return answer.to_owned();
    };
    let end = answer[start..]
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .map_or(answer.len(), |i| start + i);
    let (prefix, number, suffix) = (&answer[..start], &answer[start..end], &answer[end..]);
    let code = suffix.trim();
    let is_money = matches!(prefix, "$" | "€" | "£" | "¥" | "₽")
        || (code.len() == 3 && code.chars().all(|c| c.is_ascii_uppercase()));
    match number.parse::<f64>() {
        Ok(value) if is_money && number.contains('.') => {
            let rounded = format!("{value:.2}");
            let rounded = rounded.strip_suffix(".00").unwrap_or(&rounded);
            format!("{prefix}{rounded}{suffix}")
        }
        _ => answer.to_owned(),
    }
}

/// Group integer digits for display without changing fractions or identifiers.
fn group_digits(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut chars = text.char_indices().peekable();
    let mut previous = None;
    while let Some((start, ch)) = chars.next() {
        if !ch.is_ascii_digit() {
            result.push(ch);
            previous = Some(ch);
            continue;
        }
        let mut end = start + 1;
        while let Some(&(index, next)) = chars.peek() {
            if !next.is_ascii_digit() {
                break;
            }
            end = index + 1;
            chars.next();
        }
        let digits = &text[start..end];
        let group =
            !previous.is_some_and(|c: char| c == '.' || c.is_ascii_alphabetic() || c == '_');
        for (index, digit) in digits.chars().enumerate() {
            if group && index > 0 && (digits.len() - index).is_multiple_of(3) {
                result.push(' ');
            }
            result.push(digit);
        }
        previous = digits.chars().last();
    }
    result
}

impl Plugin for CalculatorPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> &'static str {
        "Calculator"
    }

    fn commands(&self, _app: &AppHandle) -> Vec<Command> {
        Vec::new()
    }

    fn query_commands(&self, _app: &AppHandle, query: &str) -> Vec<Command> {
        self.answer(query)
            .map(|(answer, rate_updated, rate_fetched)| {
                let question_unit = question_unit(query);
                let answer_unit = amount_unit(&answer);
                let answer = group_digits(&answer);
                Command {
                    id: command_id(ID, &answer),
                    running: false,
                    card: Some(Card {
                        question: group_digits(query.trim()),
                        answer: answer.clone(),
                        question_unit,
                        answer_unit,
                        rate_updated,
                        rate_fetched,
                    }),
                    title: answer,
                    subtitle: "Calculator",
                    icon: ICON.to_owned(),
                    file: None,
                    actions: Vec::new(),
                    shortcut: None,
                }
            })
            .into_iter()
            .collect()
    }

    /// Copies the answer (the key) and confirms with a toast.
    fn run(&self, app: &AppHandle, key: &str) -> Result<(), String> {
        let answer = key.to_owned();
        let handle = app.clone();
        app.run_on_main_thread(move || {
            pasteboard::write(&Contents::Text(answer.clone()));
            host(&handle).toast(ToastKind::Success, "Copied to clipboard", Some(answer));
        })
        .map_err(|e| e.to_string())
    }

    fn exists(&self, _key: &str) -> bool {
        false
    }

    fn records_usage(&self) -> bool {
        false
    }

    fn actions(&self, _key: &str) -> Vec<Action> {
        vec![Action {
            id: OPEN,
            title: "Copy Answer",
            shortcut: Some("Enter"),
            group: 0,
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BUDGET, Deadline, RateTable, RatesResponse, UsedRates, amount_unit, default_conversion,
        group_digits, group_divisor_units, question_unit, tidy,
    };
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::time::Instant;

    fn convert(query: &str, currency: Option<&str>) -> Option<String> {
        default_conversion(query, currency, |code| {
            matches!(code, "USD" | "EUR" | "RUB" | "JPY")
        })
    }

    #[test]
    fn identifies_units_for_simple_amounts_and_conversion_results() {
        assert_eq!(question_unit("100m to ft").as_deref(), Some("m"));
        assert_eq!(amount_unit("328.0839895 ft").as_deref(), Some("ft"));
        assert_eq!(question_unit("100 huf").as_deref(), Some("HUF"));
        assert_eq!(amount_unit("100 RUB").as_deref(), Some("RUB"));
        assert_eq!(question_unit("100m/s *2s"), None);
        assert_eq!(amount_unit("200 m").as_deref(), Some("m"));
        assert_eq!(question_unit("2 * 2"), None);
        assert_eq!(amount_unit("4"), None);
        assert_eq!(question_unit("100m to ft + 2m"), None);
        assert_eq!(question_unit("$100").as_deref(), Some("USD"));
        assert_eq!(question_unit("¥100"), None);
    }

    #[test]
    fn older_rate_cache_keeps_fetch_time_without_claiming_provider_time() {
        let table: RateTable =
            serde_json::from_str(r#"{"fetched":123,"rates":{"USD":1.0,"RUB":90.0}}"#).unwrap();
        let used = UsedRates::default();
        assert_eq!(used.lookup("RUB", || Arc::new(table)), Some(90.0));
        assert_eq!(used.timestamps(), (None, Some(123)));

        let response: RatesResponse =
            serde_json::from_str(r#"{"time_last_update_unix":100,"rates":{"USD":1.0}}"#).unwrap();
        assert_eq!(response.time_last_update_unix, Some(100));
    }

    #[test]
    fn rate_timestamp_belongs_to_used_snapshot_not_other_calculations() {
        let old = Arc::new(RateTable {
            fetched: 200,
            updated: Some(100),
            rates: HashMap::from([("USD".to_owned(), 1.0), ("RUB".to_owned(), 90.0)]),
        });
        let new = Arc::new(RateTable {
            fetched: 400,
            updated: Some(300),
            rates: HashMap::from([("USD".to_owned(), 1.0), ("RUB".to_owned(), 95.0)]),
        });
        let currency = UsedRates::default();
        let arithmetic = UsedRates::default();
        assert_eq!(currency.lookup("USD", || Arc::clone(&old)), Some(1.0));
        assert_eq!(currency.lookup("RUB", || Arc::clone(&new)), Some(90.0));
        assert_eq!(currency.timestamps(), (Some(100), None));
        assert_eq!(arithmetic.timestamps(), (None, None));
        assert_eq!(arithmetic.lookup("MISSING", || Arc::clone(&new)), None);
        assert_eq!(arithmetic.timestamps(), (None, None));
    }

    #[test]
    fn only_a_calculation_that_used_rates_has_a_timestamp() {
        struct TestHandler(Arc<UsedRates>, Arc<RateTable>);
        impl fend_core::ExchangeRateFnV2 for TestHandler {
            fn relative_to_base_currency(
                &self,
                currency: &str,
                _options: &fend_core::ExchangeRateFnV2Options,
            ) -> Result<f64, Box<dyn std::error::Error + Send + Sync + 'static>> {
                self.0
                    .lookup(currency, || Arc::clone(&self.1))
                    .ok_or_else(|| "unknown currency".into())
            }
        }
        let rates = Arc::new(RateTable {
            fetched: 200,
            updated: Some(100),
            rates: HashMap::from([("USD".to_owned(), 1.0), ("RUB".to_owned(), 90.0)]),
        });
        for (expression, expected) in [
            ("100 USD to RUB", Some(100)),
            ("2 * 2", None),
            ("1 m to ft", None),
        ] {
            let used = Arc::new(UsedRates::default());
            let mut context = fend_core::Context::new();
            context
                .set_exchange_rate_handler_v2(TestHandler(Arc::clone(&used), Arc::clone(&rates)));
            let result = fend_core::evaluate_preview_with_interrupt(
                expression,
                &context,
                &Deadline(Instant::now() + BUDGET),
            );
            assert!(!result.get_main_result().is_empty(), "{expression}");
            assert_eq!(used.timestamps().0, expected, "{expression}");
        }
    }

    #[test]
    fn chooses_currency_using_the_regional_currency() {
        for (query, expected) in [
            ("100 eur", "100 eur to RUB"),
            ("100 usd", "100 usd to RUB"),
            ("100 jpy", "100 jpy to RUB"),
            ("100 rub", "100 rub to USD"),
        ] {
            assert_eq!(convert(query, Some("RUB")).as_deref(), Some(expected));
        }
        assert_eq!(
            convert("100 usd", Some("USD")).as_deref(),
            Some("100 usd to EUR")
        );
        assert_eq!(
            convert("100 eur", Some("USD")).as_deref(),
            Some("100 eur to USD")
        );
        assert_eq!(convert("100 eur", None), None);
    }

    #[test]
    fn converts_currencies_using_exchange_rates() {
        struct TestRates;
        impl fend_core::ExchangeRateFnV2 for TestRates {
            fn relative_to_base_currency(
                &self,
                currency: &str,
                _options: &fend_core::ExchangeRateFnV2Options,
            ) -> Result<f64, Box<dyn std::error::Error + Send + Sync + 'static>> {
                match currency {
                    "USD" => Ok(1.0),
                    "EUR" => Ok(0.9),
                    "RUB" => Ok(90.0),
                    "JPY" => Ok(150.0),
                    _ => Err("unknown currency".into()),
                }
            }
        }
        let mut context = fend_core::Context::new();
        context.set_exchange_rate_handler_v2(TestRates);
        for (query, expected) in [
            ("100 eur", "10000 RUB"),
            ("100 usd", "9000 RUB"),
            ("100 jpy", "60 RUB"),
            ("90 rub", "1 USD"),
        ] {
            let expression = convert(query, Some("RUB")).unwrap();
            let result = fend_core::evaluate_preview_with_interrupt(
                &expression,
                &context,
                &Deadline(Instant::now() + BUDGET),
            );
            assert_eq!(tidy(result.get_main_result()), expected, "{query}");
        }
    }

    #[test]
    fn converts_length_in_both_directions() {
        let context = fend_core::Context::new();
        for (query, expected) in [
            ("1ft", "0.3048 m"),
            ("1m", "3.280839895 ft"),
            ("1km", "0.6213711922 mi"),
            ("1mi", "1.609344 km"),
        ] {
            let expression = convert(query, Some("RUB")).unwrap();
            let result = fend_core::evaluate_preview_with_interrupt(
                &expression,
                &context,
                &Deadline(Instant::now() + BUDGET),
            );
            assert_eq!(tidy(result.get_main_result()), expected, "{query}");
        }
    }

    #[test]
    fn leaves_other_queries_and_partial_expressions_alone() {
        for query in [
            "1",
            "1 u",
            "1 usd to rub",
            "1m/s",
            "1 m + 2 m",
            "1password",
            "1e",
            "1kg",
            "1e309m",
        ] {
            assert_eq!(convert(query, Some("RUB")), None, "{query}");
        }
    }

    #[test]
    fn division_groups_number_and_unit() {
        let mut context = fend_core::Context::new();
        for (expression, expected) in [
            ("10kb/10s to gbps", "0.000001 Gbps"),
            ("10 kB / 10 s to gbps", "0.000008 Gbps"),
            ("10 kb / (10 s) to gbps", "0.000001 Gbps"),
            ("100 m / 10 s^2", "10 m / s^2"),
            ("100 / 1e2", "1"),
        ] {
            let result =
                fend_core::evaluate(&group_divisor_units(expression), &mut context).unwrap();
            assert_eq!(result.get_main_result(), expected, "{expression}");
        }
    }

    #[test]
    fn groups_integer_digits_in_calculations() {
        assert_eq!(group_digits("10000^2"), "10 000^2");
        assert_eq!(
            group_digits("-100000000.123456 USD"),
            "-100 000 000.123456 USD"
        );
        assert_eq!(group_digits("12345.67890 + 1000"), "12 345.67890 + 1 000");
        assert_eq!(group_digits("1e1000"), "1e1000");
    }

    #[test]
    fn tidies_answers() {
        assert_eq!(tidy("4"), "4");
        assert_eq!(tidy("approx. 1.4142135624"), "1.4142135624");
        assert_eq!(tidy("approx. 4.6296296296 USD"), "4.63 USD");
        assert_eq!(tidy("800 RUB"), "800 RUB");
        assert_eq!(tidy("approx. 800.0012 RUB"), "800 RUB");
        assert_eq!(tidy("approx. $9.2592592593"), "$9.26");
        assert_eq!(tidy("approx. 62.1371192237 mi"), "62.1371192237 mi");
        assert_eq!(tidy("2097152 B"), "2097152 B");
    }
}
