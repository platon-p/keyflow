# Calculator

Status: merged

## Requirements

- «сделай лейбл внутри прямоунольного чипа и всё покрупнее (input, input label, ...)»;
  rate age should use a single relative unit such as `1s ago`, `2m ago`, `2h ago`.
- «добавь больше гэпа между чипом и значением»; use the caption `Updated` for the rate age.
- «под input/output пиши величины»: `100m to ft` → `meters` / `foot`, `100 huf` →
  `Hungarian forints` / `Russian rubles`; a complex input such as `100m/s *2s` →
  `question` / `meters`.
- «под стрелочкой пиши актуальность курса» для валютных расчётов.
- «По дефолту происходит перевод в понятную величину»; «давай просто учитывать системные данные».
  Examples: `100 eur` / `100 usd` / `100 jpy` → RUB, `100 rub` → USD, `1 ft` → metres,
  `1 m` → feet, `1 km` → miles for the user's macOS region RU / currency RUB / metric system.
- «Сделай калькулятор. Примеры: `2*2` → `4`; `10 usd to rub` → `X rub`; `2**4` → `16`;
  `2 MiB to B` → `X B`; `240 m/s * 10s` → `2400 s`.»

- «Сделай как в raycast большой result на всю ширину»
- «ввод 10000^2 ... надо группировать разряды по 3» в выражении и результате.
- Treat a number and its adjacent unit as one operand: `10kb/10s to gbps` means
  `10 kb / (10 s) to gbps`; the target unit after `to` needs no number.

## Behavior

- The calculation card labels the input and result with readable unit or currency names; a complex
  input is labelled `question`. Labels appear in rectangular chips; rate age updates relatively.
- Currency results show the rate provider's update time below the arrow. Older caches without the
  provider timestamp do not show an update time; non-currency results have no rate timestamp.
- A single amount with a currency automatically converts to the macOS region's currency; the
  region's own currency converts to USD (or EUR if the regional currency is USD). Lengths in
  metres/feet and kilometres/miles convert to the corresponding other unit. Explicit conversions
  and arithmetic keep their existing behavior.
- Plugin **Calculator** (no commands of its own; can be turned off in Settings → Extensions). When
  the root search query is a calculation, its answer is the **first result**, above the ranked
  commands: a full-width card (Raycast-like) — the query on the left, `→`, the answer on the right,
  both large and centered in their halves; selected/hovered like a row, ⌘1 / ↵ work on it.
- ↵ (**Copy Answer**, the only action) copies the answer as shown, hides the panel, toast "Copied to
  clipboard" with the answer. Not counted in usage / run log.
- The calculation card groups integer digits in threes with spaces in both the expression and answer;
  fractional digits stay unchanged. The editable search query remains unchanged.
- In arithmetic expressions, a number together with its unit forms one operand, including after
  division; conversion targets do not require a number.
- Arithmetic (`+ - * / ^ **`, parentheses, functions like `sqrt`), units and conversions
  (`2 MiB to B`, `100 km to mi`, `3 days to hours`), unit arithmetic (`240 m/s * 10s` → `2400 m` —
  the example's `2400 s` is dimensionally `m`), currencies by ISO code (`10 usd to rub`, `5 EUR in
USD`) or symbol (`10 € to $`).
- Shown only when the query has a digit (plain words like `m`, `pi`, `safari` stay app searches) and
  the answer differs from the query (`2` shows nothing). Answers drop fend's "approx." prefix; money
  is rounded to cents (`4.63 USD`, `800 RUB`), everything else keeps fend's precision.
- Currency rates: open.er-api.com (free, no key, daily rates, USD base), fetched only when a
  calculation involves a currency and the cached rates are missing or older than 12 h; cached in
  `exchange-rates.json`. The very first conversion shows nothing until the rates arrive (~1 s), then
  the panel re-runs the query by itself.

## Implementation

- For a single amount with a recognized ISO currency code or supported length unit, the calculator
  supplies a target to the existing fend evaluation. `keyflow-macos::locale` reads the regional
  currency and ISO currency codes from macOS; rates still use the existing asynchronous cache.
- The exchange-rate cache stores the provider's update time separately from the fetch time used for
  expiration. A legacy cache without the provider timestamp triggers one background refresh per
  app run. Each evaluation uses one rate-table snapshot so its displayed time matches its rates.
- The calculator supplies recognized units or ISO currency codes for each side of the card. The UI
  formats known unit names and uses the platform's English currency names; unknown units stay as-is.
- `src-tauri/plugins/calculator/`: `fend-core` `evaluate_preview_with_interrupt` (50 ms
  budget per keystroke; the preview mode already drops echoes, long and multi-line output); `Rates`
  (managed by the plugin, `ExchangeRateFnV2` handler, refresh thread, `index-updated` after a
  refresh); numeric divisors with units are grouped before evaluation; `tidy` and integer digit
  grouping for the card and copied answer (unit-tested).
- Platform: `Plugin::query_commands(app, query)` — commands for one query, put above the ranked
  results by `search`; `Plugin::records_usage`. Command id = `calculator:<answer>`.
- `keyflow-macos` `http`: the NSURLSession GET moved out of the favicon fetcher, shared.
- `Command.card` (`{question, answer}`) makes `ResultRow` draw the card instead of a row (generic,
  any plugin could use it); the calculator sets it. `builtin:calculator` icon (used in ⌘K / Settings).

## Decisions

- `fend-core` over writing a parser or `meval`: units, conversions, currencies and arbitrary
  precision out of the box, pure Rust.
- Rates from open.er-api.com: ECB-based free APIs (frankfurter) have no RUB since 2022.
- ↵ copies the answer with its unit (as shown), like Raycast.

## Open

Manual checks (not done):

- For the macOS RU region, check `100 eur`, `100 usd`, `100 jpy` → RUB and `100 rub` → USD;
  check `1ft` → m, `1m` → ft, and `1km` → mi. Confirm explicit conversions still work.
- Check the update time beneath the arrow for currency results, including cached rates; check that
  arithmetic and length results have no rate timestamp and the card layout remains readable.
- Check the labels for `100m to ft`, `100 huf` and `100m/s *2s`, including with the rate time visible.
- `10000^2` shows `10 000^2 → 100 000 000`; Enter copies the grouped answer.
- `10kb/10s to gbps` shows `0.000001 Gbps`.
- The examples from the requirements in the panel; ↵ copies, toast; ⌘V pastes the answer.
- First currency conversion after start without cached rates appears by itself after ~1 s.
- Typing app names (`safari`, `1password`, `7zip`) shows no calculator row.
- Settings → Extensions → Calculator off removes the row.
