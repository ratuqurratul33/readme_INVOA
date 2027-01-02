//! Writes one reviewed ingredient purchase. `POST /api/v1/purchases` can use the same functions.
//! The caller owns the transaction, so a failure leaves cash and stock unchanged.
use invoa_agent_security::{
    auth::ProfileScope,
    draft::LiveBalances,
    error::{ApiError, ErrorCode},
    store::StoreError,
};
use sqlx::PgConnection;

pub struct Purchase<'a> {
    pub cash_account_id: &'a str,
    pub ingredient_id: &'a str,
    pub supplier_id: Option<&'a str>,
    /// `YYYY-MM-DD` in Asia/Jakarta.
    pub date: &'a str,
    pub qty_base: i64,
    pub total_rp: i64,
    /// `purchases.source_channel`
    pub source: &'a str,
    pub notes: Option<&'a str>,
    /// Unique per profile: the same purchase cannot be written twice.
    pub idempotency_key: &'a str,
}

pub struct Locked {
    pub ingredient: String,
    pub base_unit: String,
    pub balances: LiveBalances,
}

/// Locks cash first and then the ingredient, like the OCR import, to avoid deadlocks.
pub async fn lock(
    db: &mut PgConnection,
    scope: &ProfileScope,
    cash_account_id: &str,
    ingredient_id: &str,
) -> Result<Option<Locked>, sqlx::Error> {
    let cash: Option<i64> = sqlx::query_scalar(
        "SELECT balance_rp FROM cash_accounts
         WHERE profile_id = $1 AND id = $2 AND is_active FOR UPDATE",
    )
    .bind(scope.profile_id())
    .bind(cash_account_id)
    .fetch_optional(&mut *db)
    .await?;
    let item: Option<(String, String, i64)> = sqlx::query_as(
        "SELECT name, base_unit, stock_base::bigint FROM ingredients
         WHERE profile_id = $1 AND id = $2 AND is_active FOR UPDATE",
    )
    .bind(scope.profile_id())
    .bind(ingredient_id)
    .fetch_optional(db)
    .await?;
    Ok(cash
        .zip(item)
        .map(|(cash_rp, (ingredient, base_unit, stock))| Locked {
            ingredient,
            base_unit,
            balances: LiveBalances {
                cash_rp,
                stock_base: Some(stock),
            },
        }))
}

/// Cash, stock, latest purchase price and history. The approved HPP base price stays the same.
pub async fn record(
    db: &mut PgConnection,
    scope: &ProfileScope,
    purchase: &Purchase<'_>,
) -> Result<String, StoreError> {
    let profile = scope.profile_id();
    // A past purchase belongs to its own day in the ledgers.
    let at: String = sqlx::query_scalar(
        "SELECT (CASE WHEN $1::text::date = (now() AT TIME ZONE 'Asia/Jakarta')::date THEN now()
             ELSE ($1::text::date + time '12:00') AT TIME ZONE 'Asia/Jakarta' END)::text",
    )
    .bind(purchase.date)
    .fetch_one(&mut *db)
    .await?;
    let paid = sqlx::query(
        "UPDATE cash_accounts SET balance_rp = balance_rp - $3, updated_at = now()
         WHERE profile_id = $1 AND id = $2 AND is_active AND balance_rp >= $3",
    )
    .bind(profile)
    .bind(purchase.cash_account_id)
    .bind(purchase.total_rp)
    .execute(&mut *db)
    .await?;
    if paid.rows_affected() != 1 {
        return Err(ApiError::new(
            ErrorCode::InsufficientBalance,
            "Saldo kas tidak mencukupi untuk transaksi ini.",
        )
        .into());
    }
    if let Some(supplier_id) = purchase.supplier_id {
        let valid_supplier: Option<bool> = sqlx::query_scalar(
            "SELECT true FROM partners
             WHERE profile_id = $1 AND id = $2 AND is_active AND role IN ('supplier', 'both')",
        )
        .bind(profile)
        .bind(supplier_id)
        .fetch_optional(&mut *db)
        .await?;
        if valid_supplier.is_none() {
            return Err(ApiError::new(
                ErrorCode::ConflictVersion,
                "Pemasok berubah atau sudah tidak aktif. Tinjau ulang draft.",
            )
            .into());
        }
    }
    let id: String = sqlx::query_scalar(
        "INSERT INTO purchases (id, profile_id, supplier_id, cash_account_id, purchase_date,
             total_rp, source_channel, notes, idempotency_key)
         VALUES (gen_random_uuid()::text, $1, $2, $3, $4::text::date, $5, $6, $7, $8)
         RETURNING id",
    )
    .bind(profile)
    .bind(purchase.supplier_id)
    .bind(purchase.cash_account_id)
    .bind(purchase.date)
    .bind(purchase.total_rp)
    .bind(purchase.source)
    .bind(purchase.notes)
    .bind(purchase.idempotency_key)
    .fetch_one(&mut *db)
    .await?;
    sqlx::query(
        "INSERT INTO cash_movements (id, profile_id, cash_account_id, direction, amount_rp,
             source_type, source_id, source_channel, notes, occurred_at)
         VALUES (gen_random_uuid()::text, $1, $2, 'out', $3, 'purchase', $4, $5, $6,
             $7::text::timestamptz)",
    )
    .bind(profile)
    .bind(purchase.cash_account_id)
    .bind(purchase.total_rp)
    .bind(&id)
    .bind(purchase.source)
    .bind(purchase.notes)
    .bind(&at)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "INSERT INTO purchase_lines (id, profile_id, purchase_id, ingredient_id, qty_base,
             total_price_rp, unit_price_rp)
         VALUES (gen_random_uuid()::text, $1, $2, $3, $4, $5, round($5::numeric / $4, 4))",
    )
    .bind(profile)
    .bind(&id)
    .bind(purchase.ingredient_id)
    .bind(purchase.qty_base)
    .bind(purchase.total_rp)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "UPDATE ingredients SET stock_base = stock_base + $3, updated_at = now(),
             latest_purchase_price_rp = round($4::numeric / $3, 4)
         WHERE profile_id = $1 AND id = $2",
    )
    .bind(profile)
    .bind(purchase.ingredient_id)
    .bind(purchase.qty_base)
    .bind(purchase.total_rp)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "INSERT INTO stock_movements (id, profile_id, ingredient_id, source_type, source_id,
             qty_delta_base, occurred_at)
         VALUES (gen_random_uuid()::text, $1, $2, 'purchase', $3, $4, $5::text::timestamptz)",
    )
    .bind(profile)
    .bind(purchase.ingredient_id)
    .bind(&id)
    .bind(purchase.qty_base)
    .bind(&at)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "INSERT INTO ingredient_price_histories (id, profile_id, ingredient_id, price_kind,
             unit_price_rp, qty_purchased_base, source_channel, source_ref_id, effective_at)
         VALUES (gen_random_uuid()::text, $1, $2, 'purchase_history',
             round($4::numeric / $3, 4), $3, $5, $6, $7::text::timestamptz)",
    )
    .bind(profile)
    .bind(purchase.ingredient_id)
    .bind(purchase.qty_base)
    .bind(purchase.total_rp)
    .bind(purchase.source)
    .bind(&id)
    .bind(&at)
    .execute(db)
    .await?;
    Ok(id)
}
