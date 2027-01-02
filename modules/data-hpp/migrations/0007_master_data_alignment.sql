-- Align schema with master data API requirements without changing existing ledger keys.
ALTER TABLE business_profiles
    ADD COLUMN default_tax_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN business_phone TEXT CHECK (
        business_phone IS NULL
        OR (
            btrim(business_phone) <> ''
            AND octet_length(business_phone) <= 32
            AND business_phone !~ '[[:cntrl:]]'
        )
    ),
    ADD COLUMN address TEXT CHECK (
        address IS NULL
        OR (
            btrim(address) <> ''
            AND octet_length(address) <= 300
            AND address !~ '[[:cntrl:]]'
        )
    ),
    ADD COLUMN invoice_prefix TEXT NOT NULL DEFAULT 'INV' CHECK (
        btrim(invoice_prefix) <> ''
        AND octet_length(invoice_prefix) <= 16
        AND invoice_prefix !~ '[[:space:][:cntrl:]]'
    );

ALTER TABLE partners
    ADD COLUMN email TEXT CHECK (
        email IS NULL
        OR (
            btrim(email) <> ''
            AND octet_length(email) <= 254
            AND email !~ '[[:space:][:cntrl:]]'
        )
    );

-- Keep input channel separate from source_type so UNIQUE (profile_id, source_type, source_id) holds.
ALTER TABLE cash_movements
    ADD COLUMN source_channel TEXT NOT NULL DEFAULT 'manual' CHECK (
        source_channel IN ('manual', 'csv', 'ocr', 'ai', 'seed')
    );

CREATE UNIQUE INDEX IF NOT EXISTS uq_ingredients_profile_name_norm
    ON ingredients (profile_id, LOWER(BTRIM(name)));

CREATE UNIQUE INDEX IF NOT EXISTS uq_menu_items_profile_name_norm
    ON menu_items (profile_id, LOWER(BTRIM(name)));
