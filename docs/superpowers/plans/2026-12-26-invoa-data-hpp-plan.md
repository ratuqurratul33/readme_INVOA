# INVOA Data & HPP (Wave 1) Implementation Plan

> **Status:** Branch `feat/db-seed-neon` menyelesaikan Issue `#3` dan `ADR-0001` (Issue `#2`) plus wiring Neon Postgres & Object Storage. Task 4 (Issue `#6`, kalkulator HPP Rust) dipisah ke PR berikutnya.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deliver Issue `#3` (PostgreSQL/Neon schema, idempotent Mochi Hipud seed, reset script, DB runner, 5 CSV samples, synthetic receipt, comparison dataset), Issue `#6` (deterministic Rust HPP & food cost calculator), and `ADR-0001` (Issue `#2` stock-deduction decision) on branch `feat/db-seed-hpp`.

**Architecture:** Place all Wave 1 artifacts inside `modules/data-hpp/` matching PR `#17`'s isolated module layout (`modules/agent-security/`). Pure standard PostgreSQL 16+ SQL powers both Neon and local Docker Postgres; a zero-framework Node.js runner (`scripts/db.mjs` with `pg`) handles migrations/seed/reset/verify without requiring `psql`; a deep Rust crate (`invoa-data-hpp`, edition `2024`, fixed-point `i128` math) owns unit conversion and HPP/food-cost simulation behind `calculate_menu_hpp`.

**Tech Stack:** PostgreSQL 16+ (Neon compatible), Node.js 22 (`node:test`, `pg`), Rust 1.100 (`edition = "2024"`, `serde`, `serde_json`), Clippy.

**Spec:** `docs/superpowers/specs/2026-12-26-invoa-data-hpp-design.md`

## Global Constraints

- Shell is Windows PowerShell 5.1: use `;` and `$LASTEXITCODE`, never `&&` or `||`.
- Rust crate uses `edition = "2024"` and passes `cargo clippy --all-targets -- -D warnings` with 0 warnings.
- Every business table carries `profile_id` (`BR-01`); whole rupiah columns use `BIGINT`; unit prices use `NUMERIC(14,4)` (`PRICE_SCALE = 10_000`).
- Seed entity IDs match PR `#17` `modules/agent-security/contracts/mochi-hipud.seed.json` exactly.
- Five CSV fixture headers match PR `#17` `modules/agent-security/web/src/lib/csvMapper.ts` `CSV_FIELDS`.
- No secrets committed anywhere in the repo; `.env.example` holds placeholder names only.
- Indonesian prose uses zero em-dashes and zero en-dashes.

## Review Focus

1. Non-integer per-gram unit price (`175_000 Rp / 10_000 g = 17.5 Rp/g`) must stay exact so simulated HPP is `6_550` Rp and food cost is `32.75%` (pinned in Slice 1 & Slice 3 tests).
2. Running `seed/0001_mochi_hipud_seed.sql` twice or importing duplicate CSV rows must never double cash balance, stock, or invoice rows (pinned in DB static tests and `db.mjs verify`).
3. Cross-profile access and deletion must remain isolated via `profile_id` on every business table and `WHERE profile_id = 'profile_mochi_hipud_demo'` in `reset_mochi_hipud.sql` (pinned in DB tests).
4. Incompatible unit conversions (`kg -> ml`, `l -> pcs`) and duplicate ingredient IDs inside one recipe component must return `UNIT_MISMATCH` / `INVALID_INPUT` instead of silently computing nonsense (pinned in Slice 1 & Slice 4 tests).
5. Negative margins (`hpp > selling_price`), zero batch yield (`batch_portions == 0`), and invalid target percentages (`<= 0` or `>= 100`) must surface explicit `is_loss: true` or `COST_DATA_INCOMPLETE` / `INVALID_MARGIN` errors (pinned in Slice 4 tests).

---

### Task 1: Docs, Glossary, and ADR-0001

**Files:**
- Create: `docs/superpowers/specs/2026-12-26-invoa-data-hpp-design.md`
- Create: `docs/superpowers/plans/2026-12-26-invoa-data-hpp-plan.md`
- Create: `modules/data-hpp/GLOSSARY.md`
- Create: `modules/data-hpp/docs/adr/0001-invoice-stock-deduction-on-issue.md`

- [x] **Step 1:** Create branch `feat/db-seed-hpp` from clean `main`.
- [x] **Step 2:** Write design spec, plan, domain glossary, and `ADR-0001`.
- [x] **Step 3:** Commit `docs(data-hpp): add Wave 1 design spec, implementation plan, glossary, and ADR-0001`.

### Task 2: PostgreSQL/Neon Schema, Seed, Reset, and DB Runner (Issue #3)

**Files:**
- Create: `modules/data-hpp/.gitignore`
- Create: `modules/data-hpp/.env.example`
- Create: `modules/data-hpp/scripts/package.json`
- Create: `modules/data-hpp/scripts/test/schema-and-fixtures.test.mjs`
- Create: `modules/data-hpp/migrations/0001_initial_schema.sql`
- Create: `modules/data-hpp/seed/0001_mochi_hipud_seed.sql`
- Create: `modules/data-hpp/seed/reset_mochi_hipud.sql`
- Create: `modules/data-hpp/scripts/db.mjs`

**Interfaces:**
- Produces: SQL schema tables aligned to SRS v1.3 Section 10, idempotent seed matching PR `#17` `mochi-hipud.seed.json`, CLI `node scripts/db.mjs <check|migrate|seed|reset|verify>`.

- [ ] **Step 1:** Write failing tests in `schema-and-fixtures.test.mjs` checking all SRS Section 10 tables, `profile_id` coverage, uniqueness constraints, PR `#17` seed IDs, idempotency, and scoped reset.
- [ ] **Step 2:** Run `npm test` in `modules/data-hpp/scripts` and confirm RED.
- [ ] **Step 3:** Implement `.gitignore`, `.env.example`, `0001_initial_schema.sql`, `0001_mochi_hipud_seed.sql`, `reset_mochi_hipud.sql`, and `db.mjs`.
- [ ] **Step 4:** Run `npm test` and confirm GREEN.
- [ ] **Step 5:** Commit `feat(db): add PostgreSQL/Neon schema, idempotent Mochi Hipud seed, reset, and runner`.

### Task 3: CSV Fixtures, Synthetic Receipt, and Comparison Dataset (Issue #3)

**Files:**
- Modify: `modules/data-hpp/scripts/test/schema-and-fixtures.test.mjs`
- Create: `modules/data-hpp/fixtures/csv/customers.csv`
- Create: `modules/data-hpp/fixtures/csv/materials.csv`
- Create: `modules/data-hpp/fixtures/csv/recipes.csv`
- Create: `modules/data-hpp/fixtures/csv/invoices.csv`
- Create: `modules/data-hpp/fixtures/csv/expenses.csv`
- Create: `modules/data-hpp/fixtures/receipts/bon-gula-10kg.svg`
- Create: `modules/data-hpp/fixtures/receipts/bon-gula-10kg.expected.json`
- Create: `modules/data-hpp/contracts/comparison-dataset.json`

- [ ] **Step 1:** Add failing tests validating UTF-8 CSV headers against PR `#17` `CSV_FIELDS`, valid/duplicate/error rows, historical `Lunas` invoice row, receipt SVG content, expected JSON, and comparison dataset numbers.
- [ ] **Step 2:** Run `npm test` and confirm RED.
- [ ] **Step 3:** Create all fixture files and `comparison-dataset.json`.
- [ ] **Step 4:** Run `npm test` and confirm GREEN.
- [ ] **Step 5:** Commit `feat(fixtures): add Mochi Hipud CSV samples, synthetic receipt, and comparison dataset`.

### Task 4: Deep Rust HPP Calculator Crate (Issue #6)

**Files:**
- Create: `modules/data-hpp/rust/Cargo.toml`
- Create: `modules/data-hpp/rust/src/lib.rs`
- Create: `modules/data-hpp/rust/src/error.rs`
- Create: `modules/data-hpp/rust/src/units.rs`
- Create: `modules/data-hpp/rust/src/models.rs`
- Create: `modules/data-hpp/rust/src/hpp.rs`
- Create: `modules/data-hpp/rust/src/schema.rs`
- Create: `modules/data-hpp/contracts/hpp-calculator-contract.md`
- Create: `modules/data-hpp/README.md`

**Interfaces:**
- Consumes: `SimulateHppToolInput` schema from PR `#17` `contracts/tools.json`, seed fixtures from `contracts/comparison-dataset.json`, embedded SQL from `migrations/` and `seed/`.
- Produces: `calculate_menu_hpp(&MenuHppRequest) -> Result<MenuHppReport, CalculationError>`, `apply_tool_input(MenuHppRequest, &SimulateHppToolInput) -> MenuHppRequest`, `Unit::parse`, `convert_to_base`, `unit_price_per_base_scaled`, `INITIAL_SCHEMA_SQL`, `MOCHI_HIPUD_SEED_SQL`, `RESET_MOCHI_HIPUD_SQL`.

- [ ] **Step 1:** Slice 1 (`error.rs`, `units.rs`): Red -> `cargo test` -> Green -> `cargo test`.
- [ ] **Step 2:** Slice 2 (`models.rs`, `hpp.rs` active HPP & multi-component): Red -> `cargo test` -> Green -> `cargo test`.
- [ ] **Step 3:** Slice 3 (`hpp.rs` simulation isolation & PR `#17` tool deserialization): Red -> `cargo test` -> Green -> `cargo test`.
- [ ] **Step 4:** Slice 4 (`hpp.rs` target pricing, loss flag, and error matrix): Red -> `cargo test` -> Green -> `cargo test`.
- [ ] **Step 5:** Slice 5 (`schema.rs`, `hpp-calculator-contract.md`, `README.md`): verify `cargo clippy --all-targets -- -D warnings` and `cargo test`.
- [ ] **Step 6:** Commit `feat(hpp): implement deterministic Rust HPP calculator and contract docs`.

### Task 5: Live PostgreSQL Check, Two-Axis Code Review, and PR Summary

**Files:**
- Create: `modules/data-hpp/PR_SUMMARY.md`

- [ ] **Step 1:** Check Docker availability; if active, run full live migration/seed/verify/reset/seed/verify cycle against ephemeral `postgres:16-alpine`.
- [ ] **Step 2:** Execute two-axis code review (Standards + Spec) against `main..HEAD` and fix any findings.
- [ ] **Step 3:** Write `modules/data-hpp/PR_SUMMARY.md` with real command outputs and merge-danger call, commit `docs(data-hpp): add PR summary and verification evidence`.
- [ ] **Step 4:** Run final `git status -sb`, `git log main..HEAD --oneline`, `npm test`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
