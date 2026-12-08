use axum::{
    extract::Json,
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use makhos_engine::{
    best_move as engine_best_move, legal_moves as engine_legal_moves, cell_index, DrawReason,
    Limits, Position, SearchStatus, Side, WIN,
};
use serde::{Deserialize, Serialize};

const DEFAULT_TIME_MS: u64 = 1000;
const MAX_TIME_MS: u64 = 10_000;
const MIN_TIME_MS: u64 = 50;

pub fn router() -> Router {
    Router::new()
        .route("/", get(index))
        .route("/styles.css", get(styles))
        .route("/app.js", get(script))
        .route("/api/v1/health", get(health))
        .route("/api/v1/legal-moves", post(legal_moves))
        .route("/api/v1/best-move", post(best_move))
}

async fn index() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        include_str!("../../web/index.html"),
    )
}

async fn styles() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../../web/styles.css"),
    )
}

async fn script() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        include_str!("../../web/app.js"),
    )
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    version: &'static str,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
    })
}

struct ApiError {
    status: StatusCode,
    message: String,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(serde_json::json!({ "error": self.message })),
        )
            .into_response()
    }
}

fn bad_request(message: impl Into<String>) -> ApiError {
    ApiError {
        status: StatusCode::BAD_REQUEST,
        message: message.into(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PositionRequest {
    board: Vec<i8>,
    side_to_move: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HistoryPosition {
    board: Vec<i8>,
    side_to_move: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BestMoveRequest {
    board: Vec<i8>,
    side_to_move: String,
    #[serde(default)]
    history: Vec<HistoryPosition>,
    #[serde(default)]
    no_progress: u16,
    #[serde(default = "default_time_ms")]
    time_ms: u64,
    #[serde(default)]
    depth: Option<u32>,
}

fn default_time_ms() -> u64 {
    DEFAULT_TIME_MS
}

#[derive(Serialize)]
struct MoveDto {
    from: u8,
    path: Vec<u8>,
    captured: Vec<u8>,
    promotes: bool,
}

#[derive(Serialize)]
struct LegalMovesResponse {
    status: &'static str,
    moves: Vec<MoveDto>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BestMoveResponse {
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    best_move: Option<MoveDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    score: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    score_type: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mate_in: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    depth: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nodes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    time_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

fn parse_side(value: &str) -> Result<Side, ApiError> {
    Side::parse(value).ok_or_else(|| bad_request("sideToMove must be 'light' or 'dark'"))
}

fn parse_position(board: &[i8], side: &str) -> Result<Position, ApiError> {
    Position::from_cells(board, parse_side(side)?).map_err(bad_request)
}

fn to_dto(mv: &makhos_engine::Move) -> MoveDto {
    MoveDto {
        from: cell_index(mv.from) as u8,
        path: mv
            .path_slice()
            .iter()
            .map(|&sq| cell_index(sq) as u8)
            .collect(),
        captured: mv
            .captured_slice()
            .iter()
            .map(|&sq| cell_index(sq) as u8)
            .collect(),
        promotes: mv.promotes,
    }
}

async fn legal_moves(Json(request): Json<PositionRequest>) -> Result<Json<LegalMovesResponse>, ApiError> {
    let position = parse_position(&request.board, &request.side_to_move)?;
    let moves = engine_legal_moves(&position);
    let status = if moves.is_empty() { "game_over" } else { "ok" };
    Ok(Json(LegalMovesResponse {
        status,
        moves: moves.iter().map(to_dto).collect(),
    }))
}

async fn best_move(
    Json(request): Json<BestMoveRequest>,
) -> Result<Json<BestMoveResponse>, ApiError> {
    let mut position = parse_position(&request.board, &request.side_to_move)?;
    position.no_progress = request.no_progress.min(1000);

    let mut previous_keys = Vec::with_capacity(request.history.len());
    for entry in &request.history {
        let history_position = parse_position(&entry.board, &entry.side_to_move)?;
        previous_keys.push(history_position.key());
    }

    let time_ms = if request.time_ms == 0 {
        DEFAULT_TIME_MS
    } else {
        request.time_ms.clamp(MIN_TIME_MS, MAX_TIME_MS)
    };
    let limits = Limits {
        time_ms,
        max_depth: request.depth.unwrap_or(64).clamp(1, 64),
    };

    let result = tokio::task::spawn_blocking(move || {
        engine_best_move(&position, &previous_keys, limits)
    })
    .await
    .map_err(|error| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: format!("engine task failed: {error}"),
    })?;

    match result.status {
        SearchStatus::Ok => {
            let best = result.best.expect("engine returned ok without a move");
            let (score_type, mate_in) = if result.score > WIN - 100_000 {
                (
                    "win",
                    Some(((WIN - result.score + 1) / 2).max(1) as u32),
                )
            } else if result.score < -(WIN - 100_000) {
                (
                    "loss",
                    Some(((WIN + result.score + 1) / 2).max(1) as u32),
                )
            } else {
                ("cp", None)
            };

            Ok(Json(BestMoveResponse {
                status: "ok",
                best_move: Some(to_dto(&best)),
                score: Some(result.score),
                score_type: Some(score_type),
                mate_in,
                depth: Some(result.depth),
                nodes: Some(result.nodes),
                time_ms: Some(result.time_ms),
                reason: None,
            }))
        }
        SearchStatus::Draw(reason) => {
            let reason = match reason {
                DrawReason::Threefold => "threefold repetition",
                DrawReason::NoProgress => "80-ply no-progress rule",
            };
            Ok(Json(BestMoveResponse {
                status: "draw",
                best_move: None,
                score: Some(0),
                score_type: Some("draw"),
                mate_in: None,
                depth: Some(result.depth),
                nodes: Some(result.nodes),
                time_ms: Some(result.time_ms),
                reason: Some(reason.to_string()),
            }))
        }
        SearchStatus::GameOver => Ok(Json(BestMoveResponse {
            status: "game_over",
            best_move: None,
            score: None,
            score_type: None,
            mate_in: None,
            depth: Some(result.depth),
            nodes: Some(result.nodes),
            time_ms: Some(result.time_ms),
            reason: Some("no legal moves".to_string()),
        })),
    }
}
