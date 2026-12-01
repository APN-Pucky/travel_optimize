# Travel Optimizer

A modern, lightweight, open-source web application for comparing and optimizing multiple
multimodal travel itineraries by monetary cost, travel time, comfort and connection risk.
It runs entirely in your browser — no backend, no database, no account, no paid services —
built in Rust and compiled to WebAssembly.

[Live demo](#github-pages-deployment) · [Mathematical model](#mathematical-formulation) ·
[Data format](#data-format) · [Roadmap](#roadmap)

## Screenshots

| Itineraries & segments | Results, charts & Pareto frontier |
|---|---|
| ![Itinerary editor](docs/screenshots/itineraries.png) | ![Results dashboard](docs/screenshots/results.png) |

| Sensitivity & break-even | Multi-journey comparison |
|---|---|
| ![Sensitivity analysis](docs/screenshots/sensitivity.png) | ![Journey comparison](docs/screenshots/compare.png) |

| Parameters | Dark theme |
|---|---|
| ![Global and per-journey parameters](docs/screenshots/parameters.png) | ![Dark theme](docs/screenshots/dark-mode.png) |

## Motivation

Comparing "take the train" against "fly" against "drive" is rarely just a question of ticket
price. A cheaper option that eats an extra three hours of your day, or carries a real risk of
a missed connection, may not actually be cheaper once you account for what your time and
certainty are worth to you. Spreadsheets can do this, but they don't make the trade-offs
*visible*, and they don't make it easy to ask "at what point does the expensive direct
flight start being worth it?"

Travel Optimizer makes the trade-off explicit: you assign a monetary value to your time (and,
optionally, to the risk of things going wrong), and every itinerary collapses to a single
**generalized cost** you can rank, compare, and interrogate — including *how* the ranking
would change if you valued your time differently.

## Mathematical formulation

For an itinerary `r` made up of segments `i` (legs, waits, transfers, security...), the
**generalized travel cost** is:

```
J(r) = Σ C_i  +  λ · Σ w_i·T_i  +  R(r)
```

- **`C_i`** — monetary cost of segment `i`, in EUR.
- **`T_i`** — duration of segment `i`, in hours.
- **`w_i`** — subjective time-penalty factor for that segment's transport mode (`0` = that
  time isn't felt as lost at all; `1` = the standard value of time; higher values make a mode
  feel more costly per hour, e.g. waiting in a security line).
- **`λ`** (lambda) — your monetary value of time, in EUR/hour.
- **`R(r)`** — expected monetary cost of connection risk, see below.

The app always distinguishes four related-but-different numbers for every itinerary:

| Quantity | Definition |
|---|---|
| **Actual monetary cost** | `Σ C_i` plus itinerary-level additional costs (baggage, parking, fuel, tolls, accommodation, booking fees). |
| **Actual (door-to-door) duration** | Wall-clock time from first departure to last arrival. Derived from segment timestamps when every segment has them (so explicit waiting/transfer segments aren't double-counted against the timestamp envelope); otherwise the sum of each segment's own duration. |
| **Weighted duration** | `Σ w_i·T_i` — your *subjective* time cost, in hours, before converting to money. |
| **Generalized cost** | The full `J(r)` above: monetary cost + the monetary-equivalent of weighted time (`λ · weighted duration`) + expected risk cost. |

### Connection risk

Risk is optional and itinerary-specific. Each risk entry `j` (e.g. "5% chance of missing the
connection in Paris") contributes:

```
R(r) = Σ_j  p_j · (C_recovery,j + λ · T_delay,j)
```

where `p_j` is the probability it happens, `C_recovery,j` the expected extra monetary cost if
it does (rebooking, a hotel night), and `T_delay,j` the expected extra delay in hours.

### Overnight travel

A segment can be flagged "overnight" (e.g. a night train or red-eye flight). Its time penalty
is then multiplied by a configurable **overnight multiplier**, reflecting that overnight
travel is typically felt as more costly per hour than daytime travel of the same duration.

### Break-even analysis

Because `J(r)` is affine in `λ` for a fixed itinerary — `J(r, λ) = A + λ·B`, where `A` folds in
monetary cost and the constant part of risk, and `B` folds in weighted duration and the
delay-hours part of risk — comparing two itineraries reduces to comparing two lines. The
value of time at which they cost the same is:

```
λ_crit = (A_a − A_b) / (B_b − B_a)
```

which, with no risk terms, is exactly the textbook formula `λ_crit = (C_A − C_B) / (T_B,w −
T_A,w)`. The app handles the degenerate cases explicitly: equal weighted durations (lines are
parallel — one itinerary dominates for every `λ`, or they're always tied), and a crossover
that falls at a negative `λ` (physically meaningless, so one itinerary dominates across the
whole valid domain `λ ≥ 0`).

Extending this across every itinerary in a journey gives the **lower envelope**: the sequence
of itineraries that are optimal as `λ` sweeps from 0 upward, and the breakpoints between them.
This is shown as both a chart and a compact range table.

**Important distinction:** the lower envelope is *not* the same thing as the Pareto frontier.
Every itinerary that minimizes `J(r, λ)` for some `λ ≥ 0` is Pareto-optimal (not dominated on
cost and weighted-duration simultaneously), but the converse doesn't hold — a Pareto-optimal
point that sits strictly inside the convex hull of the cost/duration cloud will never be
optimal for *any* single value of time, even though nothing dominates it outright. The app
computes both and keeps them conceptually and visually separate.

### Multi-journey aggregation

A **journey**'s alternative itineraries are mutually exclusive (you pick one); **journeys**
themselves are independent of each other (an outbound leg, a return leg, unrelated trips), so
their costs simply add. Selecting several journeys for comparison gives you combined
monetary/time/generalized totals using each journey's optimal itinerary, the same totals using
whatever you've manually picked instead, and the savings between the two. A journey can also
carry an optional **frequency per year** (e.g. "220 commutes/year") to see annualized cost and
time figures.

## Optimization parameters

| Parameter | Range | Default |
|---|---|---|
| Value of time (λ) | 0–200 EUR/h | 30 |
| Train | 0–3 | 0.5 |
| Plane | 0–3 | 0.8 |
| Car (driver) | 0–3 | 1.0 |
| Car (passenger) | 0–3 | 0.6 |
| Bus | 0–3 | 0.8 |
| Ferry | 0–3 | 0.5 |
| Walking | 0–3 | 1.0 |
| Waiting | 0–3 | 1.2 |
| Airport security | 0–3 | 1.5 |
| Transfer | 0–3 | 1.5 |
| Other | 0–3 | 1.0 |
| Overnight multiplier | 0–5 | 2.0 |

Global parameters apply to every journey. Any journey can override the value of time and/or
the overnight multiplier individually (per-mode penalty overrides live at the segment level
instead, via each segment's own penalty override). A **Reset to defaults** button restores the
table above for the global parameters at any time.

## User interface

- **Itineraries** — create/rename/duplicate/delete journeys and their alternative
  itineraries; edit segments in a compact, sortable, inline-editable table (add, remove,
  reorder); itinerary-level additional costs and connection risks; inline validation errors.
- **Results & charts** — a ranked table of every itinerary's full cost breakdown, sortable by
  any column, with optimal/cheapest/fastest badges and delta-vs-optimal; a stacked
  monetary/time/risk cost bar chart; duration-vs-cost and weighted-duration-vs-cost scatter
  plots with the Pareto frontier highlighted; a per-itinerary horizontal timeline colored by
  transport mode.
- **Sensitivity** — pairwise break-even results, the lower-envelope range table, and a
  generalized-cost-vs-λ chart with the optimal ranges bolded and the current value of time
  marked.
- **Compare journeys** — tick journeys in the sidebar to see combined/annualized statistics
  and savings vs. your manual picks.
- **Parameters** — global sliders plus per-journey overrides.
- **Data** — JSON and CSV import/export, illustrative example data, and a reset (with
  confirmation).

The interface is responsive (usable from ~360px phone width up), supports light/dark/system
themes, and ships with no JavaScript of its own beyond the small WASM-loading glue that Trunk
generates.

## Data format

### JSON (full state, lossless)

The exported JSON is the serialized `TravelCollection` — the same shape persisted to
`localStorage` — and round-trips completely, including every journey, itinerary, segment,
additional cost, connection risk, parameter override and ID. It carries a `schema_version`
field; the app will decline to load a file from a *newer* schema version than it understands
(and tell you so) rather than silently misinterpreting it.

```jsonc
{
  "schema_version": 1,
  "journeys": [
    {
      "id": 1,
      "name": "Milan -> Paris",
      "origin": "Milan",
      "destination": "Paris",
      "itineraries": [
        {
          "id": 2,
          "name": "High-speed train",
          "segments": [
            {
              "id": 3,
              "name": "Milano Centrale -> Paris Gare de Lyon",
              "mode": "Train",
              "duration_hours": 7.0,
              "cost_eur": 89.0,
              "overnight": false
            }
          ],
          "additional_costs": [],
          "risks": []
        }
      ]
    }
  ],
  "global_parameters": { "value_of_time": 30.0, "overnight_multiplier": 2.0, "...": "..." }
}
```

### CSV (itinerary data, one row per segment)

A flatter, spreadsheet-friendly format: `journey, origin, destination, date, itinerary,
segment, mode, segment_origin, segment_destination, duration_hours, cost_eur, departure,
arrival, overnight, notes`. Importing a CSV always creates fresh journeys/itineraries/segments
(grouped by the `journey`/`itinerary` name columns); additional costs, connection risks and IDs
aren't part of this format, so round-trip through JSON instead if you need those preserved.
Malformed rows are reported individually (with the offending row number) rather than aborting
the whole import.

### Validation

All costs, durations and penalty factors must be finite and non-negative; probabilities must
lie in `[0, 1]`; an itinerary's segment arrival timestamps may not precede their departure.
Validation runs both on data entry and before accepting an imported file, and reports every
problem it finds rather than stopping at the first.

## Architecture

A Cargo workspace with a strict separation between the optimization engine and the UI:

```
travel-optimizer/
├── crates/
│   ├── travel-core/     # pure Rust: model, cost math, Pareto, sensitivity, validation, CSV.
│   │                    #   No Leptos, no browser/WASM APIs, no unsafe code. Compiles native
│   │                    #   or wasm32-unknown-unknown. Reusable from a future CLI or service.
│   └── travel-web/      # Leptos (CSR) frontend: components, SVG charts, localStorage glue.
├── .github/workflows/   # CI: fmt, clippy, tests, wasm check, Trunk build, Pages deploy.
└── README.md
```

`travel-core`'s algorithms are intentionally simple (direct evaluation, `O(n²)` pairwise
comparisons) rather than asymptotically optimal, since the expected input size — a handful of
itineraries per journey, each with a handful of segments — makes that the right trade-off
against code complexity.

## Local installation and development

Prerequisites: a recent stable Rust toolchain with the `wasm32-unknown-unknown` target, and
[Trunk](https://trunkrs.dev/):

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk
```

Run the engine's test suite:

```sh
cargo test --workspace
```

Serve the app locally with hot rebuilding:

```sh
cd crates/travel-web
trunk serve --open
```

## Production build

```sh
cd crates/travel-web
trunk build --release
```

Static output lands in `crates/travel-web/dist/` — any static file host will serve it.

## GitHub Pages deployment

The included workflow (`.github/workflows/ci.yml`) builds the app with Trunk on every push to
`main` (with `--public-url` set to the repository name, so asset paths resolve correctly under
`https://<user>.github.io/<repo>/`) and, if the build is green, deploys it straight to GitHub
Pages via `actions/deploy-pages`. The one-time setup on GitHub's side:

1. Push this repository to GitHub.
2. In the repo, go to **Settings → Pages** and set **Source** to **"GitHub Actions"** (not
   "Deploy from a branch" — no `gh-pages` branch is needed).
3. Push to `main` (or re-run the workflow). The `deploy` job only runs for pushes to `main`,
   after `fmt`/`clippy`/`test`/`wasm` all pass, and publishes to the `github-pages` environment
   automatically. The site URL shows up in the **Actions** run summary and under
   **Settings → Pages**.

No other configuration (branch protection, secrets, tokens) is required — `deploy-pages` uses
the workflow's own `GITHUB_TOKEN` via OIDC (`id-token: write` in the workflow).

To deploy by hand instead:

```sh
cd crates/travel-web
trunk build --release --public-url "/<your-repo-name>/"
# push the contents of dist/ to a gh-pages branch, or point Pages at it directly
```

## Example workflows

- **Should I fly or take the train?** Create a journey, add both as alternative itineraries
  with realistic segments (including airport security and transfers for the flight), open
  **Sensitivity**, and read off the break-even value of time directly.
- **Commute cost, annualized.** Create a journey for the commute, set its frequency (e.g.
  `220`/year), add car vs. transit as alternatives, and check **Compare journeys** for the
  annual totals and savings.
- **"What if I valued my time more?"** Drag the global value-of-time slider in **Parameters**
  and watch every ranking, chart and badge update immediately — nothing is cached or requires
  a recompute step.
- **Hand-edit itineraries in a spreadsheet.** Export CSV, edit in your tool of choice, import
  back in as new journeys.

Note: the bundled example data is illustrative only — the costs and durations are rough,
representative approximations, not live ticket prices.

## Testing and quality

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check --target wasm32-unknown-unknown -p travel-core -p travel-web
cd crates/travel-web && trunk build --release
```

`travel-core` has unit/integration coverage for monetary cost, weighted duration, generalized
cost, risk penalties, ranking, Pareto dominance, break-even points and lower envelopes
(including equal-cost/equal-duration ties), multi-journey aggregation, annualized statistics,
empty/invalid inputs, and JSON round trips.

## Roadmap

- Live transport-provider integrations (flights/trains/buses) behind the same `travel-core`
  API — deliberately out of scope for this version to keep the app backend-free and
  dependency-light.
- A CLI and/or Python bindings against `travel-core`, since it has no UI-specific
  dependencies.
- Richer connection-risk modeling (correlated risks across segments, not just independent
  per-connection probabilities).
- Drag-and-drop segment reordering (currently up/down buttons) and keyboard-driven table
  editing.
- Shareable, URL-encoded itinerary links.

## License

MIT — see [LICENSE](LICENSE).
