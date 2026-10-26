//! The Calculator plugin: when the query is a calculation (`2*2`, `2 MiB to B`, `10 usd to rub`),
//! its answer is the first result; running it copies the answer. Evaluation is `fend-core`
//! (arbitrary precision, units); currency rates come from open.er-api.com, fetched only when a
//! calculation needs them, cached on disk and refreshed twice a day.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use fend_core::{Context, ExchangeRateFnV2, ExchangeRateFnV2Options, Interrupt};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use super::{Action, Card, Command, OPEN, Plugin, command_id, now_secs};
use crate::toast;
use keyflow_macos::http;
use keyflow_macos::pasteboard::{self, Contents};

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
    rates: HashMap<String, f64>,
}

/// The open.er-api.com response (only what we use).
#[derive(Deserialize)]
struct RatesResponse {
    rates: HashMap<String, f64>,
}

/// Managed by the plugin: the cached rates and their refresh.
pub struct Rates {
    app: AppHandle,
    file: Option<PathBuf>,
    table: Mutex<RateTable>,
    fetching: AtomicBool,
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
            table: Mutex::new(table),
            fetching: AtomicBool::new(false),
        })
    }

    fn lock(&self) -> MutexGuard<'_, RateTable> {
        match self.table.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Units of `currency` per 1 USD, if known. Starts a refresh when the rates are missing or old.
    fn rate(self: &Arc<Self>, currency: &str) -> Option<f64> {
        let (rate, stale) = {
            let table = self.lock();
            let stale = now_secs().saturating_sub(table.fetched) > RATES_MAX_AGE_SECS;
            (table.rates.get(currency).copied(), stale)
        };
        if stale && !self.fetching.swap(true, Ordering::SeqCst) {
            let rates = Arc::clone(self);
            std::thread::spawn(move || {
                rates.refresh();
                rates.fetching.store(false, Ordering::SeqCst);
            });
        }
        rate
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
            rates: response.rates,
        };
        if let Some(file) = &self.file
            && let Err(err) = serde_json::to_vec(&table)
                .map_err(|e| e.to_string())
                .and_then(|json| std::fs::write(file, json).map_err(|e| e.to_string()))
        {
            log::warn!("could not cache exchange rates: {err}");
        }
        *self.lock() = table;
        // The panel re-runs its query, so a conversion typed before the rates arrived shows up.
        let _ = self.app.emit("index-updated", ());
    }
}

struct RateHandler(Arc<Rates>);

impl ExchangeRateFnV2 for RateHandler {
    fn relative_to_base_currency(
        &self,
        currency: &str,
        _options: &ExchangeRateFnV2Options,
    ) -> Result<f64, Box<dyn std::error::Error + Send + Sync + 'static>> {
        self.0
            .rate(currency)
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
}

impl CalculatorPlugin {
    pub fn new(rates: Arc<Rates>) -> Self {
        let mut context = Context::new();
        context.set_exchange_rate_handler_v2(RateHandler(rates));
        Self { context }
    }

    /// The answer to `query`, if it is a calculation.
    fn answer(&self, query: &str) -> Option<String> {
        let query = query.trim();
        // Plain words ("safari", "m") would evaluate as units or constants.
        if !query.chars().any(|c| c.is_ascii_digit()) {
            return None;
        }
        let deadline = Deadline(Instant::now() + BUDGET);
        let result = fend_core::evaluate_preview_with_interrupt(query, &self.context, &deadline);
        let answer = tidy(result.get_main_result());
        (!answer.is_empty()).then_some(answer)
    }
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
            .map(|answer| Command {
                id: command_id(ID, &answer),
                card: Some(Card {
                    question: query.trim().to_owned(),
                    answer: answer.clone(),
                }),
                title: answer,
                subtitle: "Calculator",
                icon: ICON.to_owned(),
                file: None,
                actions: Vec::new(),
                shortcut: None,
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
            toast::show(
                &handle,
                toast::Kind::Success,
                "Copied to clipboard",
                Some(answer),
            );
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
    use super::tidy;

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
