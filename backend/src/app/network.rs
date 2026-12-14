use super::{AppState, auth};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
struct DeployInput {
    ip_address: String,
    hostname: String,
    port: u16,
}

#[derive(Debug, Deserialize, Serialize)]
struct DeployOutput {
    success: bool,
    message: String,
    output: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/deploy", post(deploy_network))
}

async fn deploy_network(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<DeployInput>,
) -> Result<Json<DeployOutput>, (StatusCode, Json<DeployOutput>)> {
    let actor = auth::authenticated_user_id(&state.pool, &state.auth, &headers)
        .await
        .map_err(|(status, _)| {
            (
                status,
                Json(DeployOutput {
                    success: false,
                    message: "A valid manager session is required".to_owned(),
                    output: None,
                }),
            )
        })?;
    let is_manager = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
            SELECT 1 FROM user_role ur
            INNER JOIN role r ON r.id = ur.role_id
            WHERE ur.user_id = $1 AND r.code = 'manager'
        )",
    )
    .bind(actor)
    .fetch_one(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "network manager authorization lookup failed");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(DeployOutput {
                success: false,
                message: "Unable to verify network management permission".to_owned(),
                output: None,
            }),
        )
    })?;
    if !is_manager {
        return Err((
            StatusCode::FORBIDDEN,
            Json(DeployOutput {
                success: false,
                message: "Manager permission is required".to_owned(),
                output: None,
            }),
        ));
    }

    if !valid_input(&input) {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(DeployOutput {
                success: false,
                message: "Enter a valid unused IPv4 address, .local hostname, and TCP port"
                    .to_owned(),
                output: None,
            }),
        ));
    }

    let agent_url = std::env::var("NETWORK_AGENT_URL").unwrap_or_default();
    let agent_token = std::env::var("NETWORK_AGENT_TOKEN").unwrap_or_default();
    if agent_url.is_empty() || agent_token.len() < 32 {
        return Err((
            StatusCode::SERVICE_UNAVAILABLE,
            Json(DeployOutput {
                success: false,
                message: "Network Agent is not installed or configured on this server".to_owned(),
                output: None,
            }),
        ));
    }

    tracing::info!(actor_id = %actor, target_ip = %input.ip_address, hostname = %input.hostname, port = input.port, "Manager requested network deployment");
    let endpoint = format!("{}/deploy", agent_url.trim_end_matches('/'));
    let agent_request = serde_json::json!({
        "project_id": "arttechpos",
        "ip_address": input.ip_address,
        "hostname": input.hostname,
        "port": input.port
    });
    let response = reqwest::Client::new()
        .post(endpoint)
        .bearer_auth(agent_token)
        .json(&agent_request)
        .timeout(std::time::Duration::from_secs(240))
        .send()
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "Network Agent request failed");
            (
                StatusCode::BAD_GATEWAY,
                Json(DeployOutput {
                    success: false,
                    message: "Cannot reach the Network Agent. Check that it is running on this server."
                        .to_owned(),
                    output: None,
                }),
            )
        })?;

    let status = response.status();
    let body = response
        .json::<DeployOutput>()
        .await
        .unwrap_or(DeployOutput {
            success: false,
            message: "Network Agent returned an invalid response".to_owned(),
            output: None,
        });
    if status.is_success() && body.success {
        Ok(Json(body))
    } else {
        Err((StatusCode::BAD_GATEWAY, Json(body)))
    }
}

fn valid_input(input: &DeployInput) -> bool {
    let Ok(ip) = input.ip_address.parse::<std::net::Ipv4Addr>() else {
        return false;
    };
    let octets = ip.octets();
    if octets[0] == 0 || octets[0] >= 224 || octets[3] == 0 {
        return false;
    }
    if !(1..=65535).contains(&input.port) {
        return false;
    }
    let host = input.hostname.to_ascii_lowercase();
    if host.len() > 253 || !host.ends_with(".local") {
        return false;
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && label.as_bytes()[0].is_ascii_alphanumeric()
            && label.as_bytes()[label.len() - 1].is_ascii_alphanumeric()
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    })
}
