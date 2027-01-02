//! Transactional draft decisions on PostgreSQL. Requires migrations 0003 and 0004.
//!
//! [`begin`] checks the owner, then the stored replay, then locks and checks the draft.
//! The caller writes business rows through [`OpenDraft::connection`] and finishes with
//! `approve`, `cancel` or `revise`. Dropping an [`OpenDraft`] rolls everything back.
use crate::{
    auth::{ProfileScope, Session},
    draft::{DraftImpact, DraftPlan, DraftState, DraftStatus, ToolStep, ensure_open},
    error::{ApiError, ErrorCode},
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Postgres, Row, Transaction, types::Json};

#[derive(Debug)]
pub enum StoreError {
    Rejected(ApiError),
    /// Log it and answer with a generic error. It can contain SQL details.
    Database(sqlx::Error),
}

impl From<ApiError> for StoreError {
    fn from(error: ApiError) -> Self {
        Self::Rejected(error)
    }
}

impl From<sqlx::Error> for StoreError {
    fn from(error: sqlx::Error) -> Self {
        let duplicate = error
            .as_database_error()
            .is_some_and(|e| e.code().as_deref() == Some("P0409"));
        if duplicate {
            Self::Rejected(ApiError::new(
                ErrorCode::DuplicateRequest,
                "Idempotency-Key sudah dipakai untuk permintaan berbeda.",
            ))
        } else {
            Self::Database(error)
        }
    }
}

/// Maps a verified Clerk subject to its only business profile.
pub async fn resolve_scope(pool: &PgPool, session: &Session) -> Result<ProfileScope, StoreError> {
    let owned: Vec<(String, String)> = sqlx::query_as(
        "SELECT u.id, p.id FROM users u JOIN business_profiles p ON p.owner_user_id = u.id
         WHERE u.clerk_user_id = $1 AND NOT u.is_demo LIMIT 2",
    )
    .bind(&session.sub)
    .fetch_all(pool)
    .await?;
    match owned.as_slice() {
        [(user, profile)] => Ok(ProfileScope::from_lookup(user, profile)?),
        [] => Err(ApiError::forbidden_profile().into()),
        _ => Err(ApiError::new(
            ErrorCode::AmbiguousEntity,
            "Akun memiliki beberapa profil usaha. Pilih profil terlebih dahulu.",
        )
        .into()),
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Operation<'a> {
    Approve,
    Cancel,
    /// Carries the client patch so that a changed patch cannot reuse the key.
    Revise(&'a Value),
}

impl Operation<'_> {
    const fn name(self) -> &'static str {
        match self {
            Self::Approve => "agent_draft.approve",
            Self::Cancel => "agent_draft.cancel",
            Self::Revise(_) => "agent_draft.revise",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    pub draft_id: &'a str,
    pub expected_version: u32,
    pub idempotency_key: &'a str,
    pub request_id: &'a str,
}

/// Business result stored for replay. `request_id` stays outside because it is new per response.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub data: Value,
    pub replayed: bool,
}

pub enum Decision {
    Replay(Outcome),
    Open(Box<OpenDraft>),
}

#[must_use = "dropping an open draft rolls back the transaction"]
pub struct OpenDraft {
    tx: Transaction<'static, Postgres>,
    scope: ProfileScope,
    operation: &'static str,
    key: String,
    request_id: String,
    id: String,
    version: u32,
    pub action: String,
    pub summary: String,
    pub payload: Value,
    pub impact: DraftImpact,
    pub steps: Vec<ToolStep>,
}

/// Replacement content for a revised draft, already validated and previewed by the server.
pub struct Revision<'a> {
    pub summary: &'a str,
    pub payload: &'a Value,
    pub impact: &'a DraftImpact,
    pub lifetime_minutes: i32,
    /// Returned to the client and stored for replay.
    pub result: Value,
}

pub(crate) fn valid_key(raw: &str) -> Result<&str, ApiError> {
    let key = raw.trim();
    if key.is_empty() || key.len() > 256 {
        return Err(ApiError::new(
            ErrorCode::InvalidInput,
            "Idempotency-Key tidak valid.",
        ));
    }
    Ok(key)
}

pub async fn begin(
    pool: &PgPool,
    scope: &ProfileScope,
    operation: Operation<'_>,
    request: Request<'_>,
) -> Result<Decision, StoreError> {
    let key = valid_key(request.idempotency_key)?;
    let mut tx = pool.begin().await?;

    // Permission comes first, so a replay never leaks another profile's result.
    let owner: Option<String> =
        sqlx::query_scalar("SELECT profile_id FROM agent_plans WHERE id = $1")
            .bind(request.draft_id)
            .fetch_optional(&mut *tx)
            .await?;
    let owner =
        owner.ok_or_else(|| ApiError::new(ErrorCode::NotFound, "Draft tidak ditemukan."))?;
    scope.ensure_profile(&owner)?;

    let mut fingerprint = json!({ "expected_version": request.expected_version });
    if let Operation::Revise(patch) = operation {
        fingerprint["patch"] = patch.clone();
    }
    let stored: Option<Value> =
        sqlx::query_scalar("SELECT response_body FROM claim_api_request($1, $2, $3, $4, $5)")
            .bind(scope.profile_id())
            .bind(operation.name())
            .bind(key)
            .bind(request.draft_id)
            .bind(fingerprint)
            .fetch_optional(&mut *tx)
            .await?;
    if let Some(data) = stored {
        return Ok(Decision::Replay(Outcome {
            data,
            replayed: true,
        }));
    }

    // clock_timestamp() because now() is fixed before a possible wait on the row lock.
    // A draft without expires_at counts as expired.
    let row = sqlx::query(
        "SELECT version, status, action, summary, payload_json, impact_json, steps_json,
                COALESCE(expires_at <= clock_timestamp(), TRUE) AS expired
         FROM agent_plans WHERE id = $1 FOR UPDATE",
    )
    .bind(request.draft_id)
    .fetch_one(&mut *tx)
    .await?;
    let status: String = row.try_get("status")?;
    let status = match status.as_str() {
        "awaiting_approval" => DraftStatus::AwaitingApproval,
        "approved" => DraftStatus::Approved,
        "expired" => DraftStatus::Expired,
        _ => DraftStatus::Cancelled,
    };
    let version = u32::try_from(row.try_get::<i32, _>("version")?)
        .map_err(|e| sqlx::Error::Decode(e.into()))?;
    let state = DraftState {
        profile_id: &owner,
        status,
        version,
        expired: row.try_get("expired")?,
    };
    ensure_open(state, scope, request.expected_version)?;

    Ok(Decision::Open(Box::new(OpenDraft {
        scope: scope.clone(),
        operation: operation.name(),
        key: key.to_string(),
        request_id: request.request_id.to_string(),
        id: request.draft_id.to_string(),
        version,
        action: row.try_get("action")?,
        summary: row.try_get("summary")?,
        steps: row.try_get::<Json<Vec<ToolStep>>, _>("steps_json")?.0,
        payload: row.try_get("payload_json")?,
        impact: row.try_get::<Json<DraftImpact>, _>("impact_json")?.0,
        tx,
    })))
}

impl OpenDraft {
    /// Lock balances, call `draft::ensure_balances` and write business rows here.
    pub fn connection(&mut self) -> &mut PgConnection {
        &mut self.tx
    }

    /// The stored purchase draft in the shape of the approval panel.
    pub fn plan(&self, status: DraftStatus, title: String) -> DraftPlan {
        DraftPlan {
            id: self.id.clone(),
            profile_id: self.scope.profile_id().into(),
            version: self.version,
            status,
            action: self.action.clone(),
            title,
            summary: self.summary.clone(),
            quantity: self.payload["quantity"].as_f64(),
            unit: self.payload["unit"].as_str().map(Into::into),
            amount_rp: self.payload["total_price_rp"]
                .as_i64()
                .or_else(|| self.payload["amount_rp"].as_i64())
                .unwrap_or_default(),
            impact: self.impact.clone(),
            steps: self.steps.clone(),
            payload: self.payload.clone(),
        }
    }

    /// Call after the business rows are written on the same connection.
    pub async fn approve(self, result: Value) -> Result<Outcome, StoreError> {
        self.require(Operation::Approve)?;
        self.resolve("approved", "success", result).await
    }

    /// Closes the draft without touching cash or stock.
    pub async fn cancel(self) -> Result<Outcome, StoreError> {
        self.require(Operation::Cancel)?;
        self.resolve("cancelled", "cancelled", json!({})).await
    }

    pub async fn revise(mut self, revision: Revision<'_>) -> Result<Outcome, StoreError> {
        self.require(Operation::Revise(&Value::Null))?;
        self.version += 1;
        sqlx::query(
            "UPDATE agent_plans SET version = version + 1, summary = $2, payload_json = $3,
                 impact_json = $4, updated_at = now(),
                 expires_at = clock_timestamp() + make_interval(mins => $5)
             WHERE id = $1",
        )
        .bind(&self.id)
        .bind(revision.summary)
        .bind(revision.payload)
        .bind(Json(revision.impact))
        .bind(revision.lifetime_minutes)
        .execute(&mut *self.tx)
        .await?;
        self.finish("awaiting_approval", "success", revision.result)
            .await
    }

    /// A caller cannot approve through a key that was claimed for another operation.
    fn require(&self, operation: Operation<'_>) -> Result<(), StoreError> {
        if self.operation == operation.name() {
            Ok(())
        } else {
            Err(ApiError::new(ErrorCode::InternalError, "Operasi draft tidak sesuai.").into())
        }
    }

    async fn resolve(
        mut self,
        status: &str,
        outcome: &str,
        result: Value,
    ) -> Result<Outcome, StoreError> {
        sqlx::query(
            "UPDATE agent_plans SET status = $2, resolved_at = now(), resolved_by = $3,
                 updated_at = now() WHERE id = $1",
        )
        .bind(&self.id)
        .bind(status)
        .bind(self.scope.user_id())
        .execute(&mut *self.tx)
        .await?;
        self.finish(status, outcome, result).await
    }

    async fn finish(
        mut self,
        status: &str,
        outcome: &str,
        result: Value,
    ) -> Result<Outcome, StoreError> {
        let data = json!({
            "id": self.id, "version": self.version, "status": status, "result": result,
        });
        sqlx::query(
            "INSERT INTO audit_logs (id, profile_id, actor_user_id, source_channel, action,
                 entity_type, entity_id, plan_version, after_json, outcome, trace_id)
             VALUES (gen_random_uuid()::text, $1, $2, 'ai', $3, 'agent_plan', $4, $5, $6, $7, $8)",
        )
        .bind(self.scope.profile_id())
        .bind(self.scope.user_id())
        .bind(self.operation)
        .bind(&self.id)
        .bind(self.version as i32)
        .bind(&data)
        .bind(outcome)
        .bind(&self.request_id)
        .execute(&mut *self.tx)
        .await?;
        sqlx::query("SELECT complete_api_request($1, $2, $3, 200, $4)")
            .bind(self.scope.profile_id())
            .bind(self.operation)
            .bind(&self.key)
            .bind(&data)
            .execute(&mut *self.tx)
            .await?;
        self.tx.commit().await?;
        Ok(Outcome {
            data,
            replayed: false,
        })
    }
}
