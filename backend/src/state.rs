use invoa_agent_security::{assistant::Assistant, llm::ChatCompletions};
use std::sync::Arc;

/// Without a configured provider only complete purchase sentences are understood.
pub type Agent = Arc<Assistant<Option<ChatCompletions>>>;

#[derive(Clone)]
pub struct AppState {
    pub agent: Agent,
    pub verifier: Option<invoa_agent_security::auth::Verifier>,
    pub pool: Option<sqlx::PgPool>,
}
