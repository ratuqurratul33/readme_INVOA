-- INVOA AGENT initial schema (SRS v1.3, BR-01..BR-17, ADR-0001).
-- Standard PostgreSQL 16+ SQL; compatible with both Neon PostgreSQL and local Docker Postgres.
-- Whole rupiah values use BIGINT; per-base-unit prices use NUMERIC(14,4) so fractional Rp/g stays exact.
-- Tenant-owned parent tables expose UNIQUE (profile_id, id) so child FKs enforce same-profile isolation (BR-01).

CREATE TABLE IF NOT EXISTS schema_migrations (
    version TEXT PRIMARY KEY,
    applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    email TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    display_name TEXT NOT NULL,
    is_demo BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS business_profiles (
    id TEXT PRIMARY KEY,
    owner_user_id TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    currency TEXT NOT NULL DEFAULT 'IDR' CHECK (currency = 'IDR'),
    default_tax_name TEXT,
    default_tax_rate_pct NUMERIC(5,2) NOT NULL DEFAULT 0 CHECK (default_tax_rate_pct >= 0 AND default_tax_rate_pct <= 100),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS partners (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    role TEXT NOT NULL CHECK (role IN ('customer', 'supplier', 'both')),
    name TEXT NOT NULL,
    phone TEXT,
    address TEXT,
    notes TEXT,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, id)
);
CREATE INDEX IF NOT EXISTS idx_partners_profile_role ON partners (profile_id, role);
CREATE INDEX IF NOT EXISTS idx_partners_profile_name ON partners (profile_id, LOWER(name));

CREATE TABLE IF NOT EXISTS cash_accounts (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    account_type TEXT NOT NULL DEFAULT 'cash' CHECK (account_type IN ('cash', 'bank', 'ewallet')),
    opening_balance_rp BIGINT NOT NULL DEFAULT 0 CHECK (opening_balance_rp >= 0),
    balance_rp BIGINT NOT NULL DEFAULT 0 CHECK (balance_rp >= 0),
    opening_balance_date DATE NOT NULL DEFAULT CURRENT_DATE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, id),
    UNIQUE (profile_id, name)
);

CREATE TABLE IF NOT EXISTS cash_movements (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    cash_account_id TEXT NOT NULL,
    direction TEXT NOT NULL CHECK (direction IN ('in', 'out')),
    amount_rp BIGINT NOT NULL CHECK (amount_rp > 0),
    source_type TEXT NOT NULL CHECK (source_type IN ('opening_balance', 'payment', 'purchase', 'expense', 'adjustment')),
    source_id TEXT NOT NULL,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    notes TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, source_type, source_id),
    FOREIGN KEY (profile_id, cash_account_id) REFERENCES cash_accounts(profile_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS idx_cash_movements_profile_account ON cash_movements (profile_id, cash_account_id, occurred_at DESC);

CREATE TABLE IF NOT EXISTS ingredients (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    category TEXT NOT NULL CHECK (category IN ('Bahan', 'Kemasan', 'Operasional')),
    base_unit TEXT NOT NULL CHECK (base_unit IN ('g', 'ml', 'pcs')),
    stock_base NUMERIC(14,3) NOT NULL DEFAULT 0 CHECK (stock_base >= 0),
    minimum_base NUMERIC(14,3) NOT NULL DEFAULT 0 CHECK (minimum_base >= 0),
    base_unit_price_rp NUMERIC(14,4) NOT NULL CHECK (base_unit_price_rp > 0),
    latest_purchase_price_rp NUMERIC(14,4) NOT NULL CHECK (latest_purchase_price_rp > 0),
    base_price_version INT NOT NULL DEFAULT 1 CHECK (base_price_version > 0),
    base_price_effective_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, id),
    UNIQUE (profile_id, name)
);
CREATE INDEX IF NOT EXISTS idx_ingredients_profile ON ingredients (profile_id);

CREATE TABLE IF NOT EXISTS ingredient_price_histories (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    ingredient_id TEXT NOT NULL,
    price_kind TEXT NOT NULL CHECK (price_kind IN ('base_hpp', 'purchase_history')),
    unit_price_rp NUMERIC(14,4) NOT NULL CHECK (unit_price_rp > 0),
    qty_purchased_base NUMERIC(14,3) CHECK (qty_purchased_base IS NULL OR qty_purchased_base > 0),
    source_channel TEXT NOT NULL CHECK (source_channel IN ('manual', 'csv', 'ocr', 'ai', 'seed')),
    source_ref_id TEXT,
    base_price_version INT CHECK (base_price_version IS NULL OR base_price_version > 0),
    effective_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    approved_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    FOREIGN KEY (profile_id, ingredient_id) REFERENCES ingredients(profile_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS idx_price_history_profile_ing ON ingredient_price_histories (profile_id, ingredient_id, effective_at DESC);
CREATE UNIQUE INDEX IF NOT EXISTS uq_ingredient_base_price_version
    ON ingredient_price_histories (ingredient_id, base_price_version)
    WHERE price_kind = 'base_hpp' AND base_price_version IS NOT NULL;

CREATE TABLE IF NOT EXISTS stock_movements (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    ingredient_id TEXT NOT NULL,
    -- ADR-0001: separate invoice_issue and invoice_cancel_restore prevent double deduction on payment.
    source_type TEXT NOT NULL CHECK (source_type IN (
        'opening_stock',
        'purchase',
        'invoice_issue',
        'invoice_cancel_restore',
        'adjustment',
        'csv_import'
    )),
    source_id TEXT NOT NULL,
    qty_delta_base NUMERIC(14,3) NOT NULL CHECK (qty_delta_base <> 0),
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    notes TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, ingredient_id, source_type, source_id),
    CHECK (
        (source_type IN ('opening_stock', 'purchase', 'invoice_cancel_restore') AND qty_delta_base > 0)
        OR (source_type = 'invoice_issue' AND qty_delta_base < 0)
        OR (source_type IN ('adjustment', 'csv_import') AND qty_delta_base <> 0)
    ),
    FOREIGN KEY (profile_id, ingredient_id) REFERENCES ingredients(profile_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS idx_stock_movements_profile_ing ON stock_movements (profile_id, ingredient_id, occurred_at DESC);

CREATE TABLE IF NOT EXISTS recipe_components (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    batch_portions NUMERIC(14,3) NOT NULL CHECK (batch_portions > 0),
    notes TEXT,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, id),
    UNIQUE (profile_id, name)
);

CREATE TABLE IF NOT EXISTS recipe_lines (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    recipe_component_id TEXT NOT NULL,
    ingredient_id TEXT NOT NULL,
    qty_base NUMERIC(14,3) NOT NULL CHECK (qty_base > 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (recipe_component_id, ingredient_id),
    FOREIGN KEY (profile_id, recipe_component_id) REFERENCES recipe_components(profile_id, id) ON DELETE CASCADE,
    FOREIGN KEY (profile_id, ingredient_id) REFERENCES ingredients(profile_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS idx_recipe_lines_profile ON recipe_lines (profile_id, recipe_component_id);

CREATE TABLE IF NOT EXISTS menu_items (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    selling_price_rp BIGINT NOT NULL CHECK (selling_price_rp > 0),
    packaging_cost_rp BIGINT NOT NULL DEFAULT 0 CHECK (packaging_cost_rp >= 0),
    direct_other_cost_rp BIGINT NOT NULL DEFAULT 0 CHECK (direct_other_cost_rp >= 0),
    price_version INT NOT NULL DEFAULT 1 CHECK (price_version > 0),
    is_available BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, id),
    UNIQUE (profile_id, name)
);
CREATE INDEX IF NOT EXISTS idx_menu_items_profile ON menu_items (profile_id);

CREATE TABLE IF NOT EXISTS menu_compositions (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    menu_item_id TEXT NOT NULL,
    recipe_component_id TEXT NOT NULL,
    portions_per_menu NUMERIC(14,3) NOT NULL DEFAULT 1 CHECK (portions_per_menu > 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (menu_item_id, recipe_component_id),
    FOREIGN KEY (profile_id, menu_item_id) REFERENCES menu_items(profile_id, id) ON DELETE CASCADE,
    FOREIGN KEY (profile_id, recipe_component_id) REFERENCES recipe_components(profile_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS idx_menu_compositions_profile ON menu_compositions (profile_id, menu_item_id);

CREATE TABLE IF NOT EXISTS menu_price_histories (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    menu_item_id TEXT NOT NULL,
    old_selling_price_rp BIGINT NOT NULL CHECK (old_selling_price_rp > 0),
    new_selling_price_rp BIGINT NOT NULL CHECK (new_selling_price_rp > 0),
    reason TEXT,
    changed_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    changed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    FOREIGN KEY (profile_id, menu_item_id) REFERENCES menu_items(profile_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS idx_menu_price_histories_profile ON menu_price_histories (profile_id, menu_item_id, changed_at DESC);

CREATE TABLE IF NOT EXISTS campaigns (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    start_date DATE NOT NULL,
    end_date DATE NOT NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('draft', 'active', 'ended')),
    notes TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, id),
    CHECK (end_date >= start_date)
);
CREATE INDEX IF NOT EXISTS idx_campaigns_profile_dates ON campaigns (profile_id, start_date, end_date);

CREATE TABLE IF NOT EXISTS campaign_items (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    campaign_id TEXT NOT NULL,
    menu_item_id TEXT NOT NULL,
    discount_amount_rp BIGINT NOT NULL CHECK (discount_amount_rp >= 0),
    UNIQUE (campaign_id, menu_item_id),
    FOREIGN KEY (profile_id, campaign_id) REFERENCES campaigns(profile_id, id) ON DELETE CASCADE,
    FOREIGN KEY (profile_id, menu_item_id) REFERENCES menu_items(profile_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS idx_campaign_items_profile ON campaign_items (profile_id, menu_item_id);

CREATE TABLE IF NOT EXISTS invoices (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    invoice_number TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('draft', 'unpaid', 'paid', 'cancelled')),
    issue_date DATE NOT NULL,
    due_date DATE,
    subtotal_rp BIGINT NOT NULL CHECK (subtotal_rp >= 0),
    discount_total_rp BIGINT NOT NULL DEFAULT 0 CHECK (discount_total_rp >= 0),
    tax_name TEXT,
    tax_rate_pct NUMERIC(5,2) NOT NULL DEFAULT 0 CHECK (tax_rate_pct >= 0 AND tax_rate_pct <= 100),
    tax_base_rp BIGINT NOT NULL CHECK (tax_base_rp >= 0),
    tax_amount_rp BIGINT NOT NULL DEFAULT 0 CHECK (tax_amount_rp >= 0),
    total_rp BIGINT NOT NULL CHECK (total_rp >= 0),
    -- BR-15: historical CSV invoices do not alter live cash or trigger stock deductions.
    is_historical BOOLEAN NOT NULL DEFAULT FALSE,
    source_channel TEXT NOT NULL DEFAULT 'manual' CHECK (source_channel IN ('manual', 'csv', 'ai', 'seed')),
    notes TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, id),
    UNIQUE (profile_id, invoice_number),
    CHECK (due_date IS NULL OR due_date >= issue_date),
    CHECK (tax_base_rp = subtotal_rp - discount_total_rp),
    CHECK (total_rp = tax_base_rp + tax_amount_rp),
    FOREIGN KEY (profile_id, customer_id) REFERENCES partners(profile_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS idx_invoices_profile_status ON invoices (profile_id, status, due_date);

CREATE TABLE IF NOT EXISTS invoice_lines (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    invoice_id TEXT NOT NULL,
    menu_item_id TEXT,
    item_name_snapshot TEXT NOT NULL,
    qty NUMERIC(14,3) NOT NULL CHECK (qty > 0),
    unit_price_rp BIGINT NOT NULL CHECK (unit_price_rp > 0),
    line_subtotal_rp BIGINT NOT NULL CHECK (line_subtotal_rp > 0),
    campaign_id TEXT,
    discount_source TEXT NOT NULL DEFAULT 'none' CHECK (discount_source IN ('none', 'campaign', 'manual')),
    discount_amount_rp BIGINT NOT NULL DEFAULT 0 CHECK (discount_amount_rp >= 0 AND discount_amount_rp <= line_subtotal_rp),
    line_total_rp BIGINT NOT NULL CHECK (line_total_rp >= 0),
    CHECK (line_total_rp = line_subtotal_rp - discount_amount_rp),
    CHECK (
        (discount_source = 'none' AND campaign_id IS NULL AND discount_amount_rp = 0)
        OR (discount_source = 'campaign' AND campaign_id IS NOT NULL)
        OR (discount_source = 'manual' AND campaign_id IS NULL)
    ),
    FOREIGN KEY (profile_id, invoice_id) REFERENCES invoices(profile_id, id) ON DELETE CASCADE,
    FOREIGN KEY (profile_id, menu_item_id) REFERENCES menu_items(profile_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (profile_id, campaign_id) REFERENCES campaigns(profile_id, id) ON DELETE SET NULL
);
CREATE INDEX IF NOT EXISTS idx_invoice_lines_profile_invoice ON invoice_lines (profile_id, invoice_id);

CREATE TABLE IF NOT EXISTS payments (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    invoice_id TEXT NOT NULL,
    cash_account_id TEXT NOT NULL,
    amount_rp BIGINT NOT NULL CHECK (amount_rp > 0),
    payment_method TEXT NOT NULL,
    paid_at TIMESTAMPTZ NOT NULL,
    reference_note TEXT,
    idempotency_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    -- BR-05: full payment only, at most one payment per invoice.
    UNIQUE (profile_id, id),
    UNIQUE (invoice_id),
    UNIQUE (profile_id, idempotency_key),
    FOREIGN KEY (profile_id, invoice_id) REFERENCES invoices(profile_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (profile_id, cash_account_id) REFERENCES cash_accounts(profile_id, id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS receipts (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    payment_id TEXT NOT NULL,
    receipt_number TEXT NOT NULL,
    issued_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    pdf_object_key TEXT,
    UNIQUE (payment_id),
    UNIQUE (profile_id, receipt_number),
    FOREIGN KEY (profile_id, payment_id) REFERENCES payments(profile_id, id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS purchases (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    supplier_id TEXT,
    cash_account_id TEXT NOT NULL,
    purchase_date DATE NOT NULL,
    total_rp BIGINT NOT NULL CHECK (total_rp > 0),
    is_historical BOOLEAN NOT NULL DEFAULT FALSE,
    source_channel TEXT NOT NULL DEFAULT 'manual' CHECK (source_channel IN ('manual', 'csv', 'ocr', 'ai', 'seed')),
    notes TEXT,
    idempotency_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, id),
    UNIQUE (profile_id, idempotency_key),
    FOREIGN KEY (profile_id, supplier_id) REFERENCES partners(profile_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (profile_id, cash_account_id) REFERENCES cash_accounts(profile_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS idx_purchases_profile_date ON purchases (profile_id, purchase_date DESC);

CREATE TABLE IF NOT EXISTS purchase_lines (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    purchase_id TEXT NOT NULL,
    ingredient_id TEXT NOT NULL,
    qty_base NUMERIC(14,3) NOT NULL CHECK (qty_base > 0),
    total_price_rp BIGINT NOT NULL CHECK (total_price_rp > 0),
    unit_price_rp NUMERIC(14,4) NOT NULL CHECK (unit_price_rp > 0),
    FOREIGN KEY (profile_id, purchase_id) REFERENCES purchases(profile_id, id) ON DELETE CASCADE,
    FOREIGN KEY (profile_id, ingredient_id) REFERENCES ingredients(profile_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS idx_purchase_lines_profile_purchase ON purchase_lines (profile_id, purchase_id);

CREATE TABLE IF NOT EXISTS expenses (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    cash_account_id TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'Operasional',
    title TEXT NOT NULL,
    amount_rp BIGINT NOT NULL CHECK (amount_rp > 0),
    expense_date DATE NOT NULL,
    is_historical BOOLEAN NOT NULL DEFAULT FALSE,
    source_channel TEXT NOT NULL DEFAULT 'manual' CHECK (source_channel IN ('manual', 'csv', 'ai', 'seed')),
    notes TEXT,
    idempotency_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, idempotency_key),
    FOREIGN KEY (profile_id, cash_account_id) REFERENCES cash_accounts(profile_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS idx_expenses_profile_date ON expenses (profile_id, expense_date DESC);

CREATE TABLE IF NOT EXISTS import_batches (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    -- BR-17 & SRS 11.4: allow cash/opening balance and read-only report_archive imports.
    dataset_type TEXT NOT NULL CHECK (dataset_type IN ('customer', 'material', 'recipe', 'invoice', 'expense', 'cash', 'report_archive')),
    filename TEXT NOT NULL,
    content_fingerprint TEXT NOT NULL,
    column_mapping_json JSONB NOT NULL,
    mapping_source TEXT NOT NULL CHECK (mapping_source IN ('ai', 'local_fallback', 'manual')),
    valid_count INT NOT NULL DEFAULT 0 CHECK (valid_count >= 0),
    duplicate_count INT NOT NULL DEFAULT 0 CHECK (duplicate_count >= 0),
    error_count INT NOT NULL DEFAULT 0 CHECK (error_count >= 0),
    status TEXT NOT NULL CHECK (status IN ('preview', 'confirmed', 'cancelled')),
    confirmed_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    confirmed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, id),
    UNIQUE (profile_id, dataset_type, content_fingerprint),
    CHECK (status <> 'confirmed' OR (confirmed_by IS NOT NULL AND confirmed_at IS NOT NULL))
);

CREATE TABLE IF NOT EXISTS import_rows (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    batch_id TEXT NOT NULL,
    row_index INT NOT NULL CHECK (row_index >= 0),
    row_status TEXT NOT NULL CHECK (row_status IN ('valid', 'duplicate', 'error', 'imported')),
    duplicate_fingerprint TEXT,
    payload_json JSONB NOT NULL,
    issues_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    UNIQUE (batch_id, row_index),
    FOREIGN KEY (profile_id, batch_id) REFERENCES import_batches(profile_id, id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_import_rows_profile_batch ON import_rows (profile_id, batch_id);

CREATE TABLE IF NOT EXISTS ocr_drafts (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    object_key TEXT,
    raw_extraction_json JSONB NOT NULL,
    corrected_payload_json JSONB,
    status TEXT NOT NULL CHECK (status IN ('draft', 'awaiting_approval', 'approved', 'cancelled', 'expired', 'failed')),
    confidence_notes TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_ocr_drafts_profile_status ON ocr_drafts (profile_id, status);

CREATE TABLE IF NOT EXISTS agent_plans (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    version INT NOT NULL DEFAULT 1 CHECK (version > 0),
    action TEXT NOT NULL,
    summary TEXT NOT NULL,
    payload_json JSONB NOT NULL,
    impact_json JSONB NOT NULL,
    steps_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    status TEXT NOT NULL CHECK (status IN ('draft', 'awaiting_approval', 'approved', 'revised', 'cancelled', 'expired', 'failed')),
    idempotency_key TEXT,
    expires_at TIMESTAMPTZ,
    resolved_at TIMESTAMPTZ,
    resolved_by TEXT REFERENCES users(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, idempotency_key)
);
CREATE INDEX IF NOT EXISTS idx_agent_plans_profile_status ON agent_plans (profile_id, status, created_at DESC);

CREATE TABLE IF NOT EXISTS audit_logs (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES business_profiles(id) ON DELETE RESTRICT,
    actor_user_id TEXT REFERENCES users(id) ON DELETE RESTRICT,
    source_channel TEXT NOT NULL CHECK (source_channel IN ('manual', 'csv', 'ocr', 'ai', 'system')),
    action TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT,
    plan_version INT,
    before_json JSONB,
    after_json JSONB,
    outcome TEXT NOT NULL CHECK (outcome IN ('success', 'rejected', 'failed', 'cancelled')),
    reason TEXT,
    trace_id TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_audit_logs_profile_time ON audit_logs (profile_id, created_at DESC);
