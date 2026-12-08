use axum::http::StatusCode;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorizationError {
    Forbidden,
    Database,
}

/// Checks the current database role assignments on every call.
/// Do not trust role or permission claims supplied by the browser.
pub async fn require_permission(
    pool: &PgPool,
    user_id: Uuid,
    permission_code: &str,
) -> Result<(), AuthorizationError> {
    let allowed = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
            SELECT 1
            FROM user_role ur
            INNER JOIN role_permission rp ON rp.role_id = ur.role_id
            INNER JOIN permission p ON p.id = rp.permission_id
            INNER JOIN app_user u ON u.id = ur.user_id
            WHERE ur.user_id = $1
              AND p.code = $2
              AND u.is_active = TRUE
              AND u.password_reset_required = FALSE
        )",
    )
    .bind(user_id)
    .bind(permission_code)
    .fetch_one(pool)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "permission lookup failed");
        AuthorizationError::Database
    })?;

    if allowed {
        Ok(())
    } else {
        Err(AuthorizationError::Forbidden)
    }
}

impl AuthorizationError {
    pub fn status_code(self) -> StatusCode {
        match self {
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::Database => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}
