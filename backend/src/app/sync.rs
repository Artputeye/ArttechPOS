use axum::{Router, routing::post};

use super::{AppState, sales};

/// Receives one offline POS sale event. The checkout handler provides the same
/// server-side validation, transaction boundary and idempotency guarantee as online checkout.
pub fn router() -> Router<AppState> {
    Router::new().route("/sales", post(sales::checkout))
}
