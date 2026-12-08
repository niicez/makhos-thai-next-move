use std::sync::Arc;

use axum::{
    extract::{Json, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use makhos_engine::{
    best_move as engine_best_move, cell_index, legal_moves as engine_legal_moves, DrawReason,
    Limits, Position, SearchSource, SearchStatus, Side, Tablebase, DEFAULT_MAX_NODES, WIN,
};
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

const MIN_MAX_NODES: u64 = 10_000;
const MAX_MAX_NODES: u64 = 1_000_000_000;
pub(crate) const MAX_THREADS: u32 = 32;
const MAX_CONCURRENT_SEARCHES: usize = 2;

#[derive(Clone)]
pub struct AppState {
    pub tablebase: Arc<Tablebase>,
    pub default_threads: u32,
    pub search_slots: Arc<Semaphore>,
}

pub fn router(tablebase: Arc<Tablebase>, default_threads: u32) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/styles.css", get(styles))
        .route("/app.js", get(script))
        .route("/api/v1/health", get(health))
        .route("/api/v1/legal-moves", post(legal_moves))
        .route("/api/v1/best-move", post(best_move))
        .with_state(AppState {
            tablebase,
            default_threads,
            search_slots: Arc::new(Semaphore::new(MAX_CONCURRENT_SEARCHES)),
        })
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
    #[serde(default)]
    max_nodes: Option<u64>,
    #[serde(default)]
    depth: Option<u32>,
    #[serde(default)]
    threads: Option<u32>,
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
    source: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    proven: Option<bool>,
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
    State(state): State<AppState>,
    Json(request): Json<BestMoveRequest>,
) -> Result<Json<BestMoveResponse>, ApiError> {
    let mut position = parse_position(&request.board, &request.side_to_move)?;
    position.no_progress = request.no_progress.min(1000);

    let mut previous_keys = Vec::with_capacity(request.history.len());
    for entry in &request.history {
        let history_position = parse_position(&entry.board, &entry.side_to_move)?;
        previous_keys.push(history_position.key());
    }

    let max_nodes = request
        .max_nodes
        .unwrap_or(DEFAULT_MAX_NODES)
        .clamp(MIN_MAX_NODES, MAX_MAX_NODES);
    let threads = request
        .threads
        .unwrap_or(state.default_threads)
        .clamp(1, MAX_THREADS);
    let limits = Limits {
        max_nodes,
        max_depth: request.depth.unwrap_or(64).clamp(1, 64),
        threads,
    };

    let permit = state
        .search_slots
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| ApiError {
            status: StatusCode::SERVICE_UNAVAILABLE,
            message: "search queue unavailable".to_string(),
        })?;

    let tablebase = state.tablebase.clone();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        engine_best_move(
            &position,
            &previous_keys,
            limits,
            Some(tablebase.as_ref()),
        )
    })
    .await
    .map_err(|error| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: format!("engine task failed: {error}"),
    })?;

    match result.status {
        SearchStatus::Ok => {
            let best = result.best.expect("engine returned ok without a move");
            let (score_type, mate_in) = if result.source == SearchSource::Tablebase
                && result.score == 0
            {
                ("draw", None)
            } else if result.score > WIN - 100_000 {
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
            let source = match result.source {
                SearchSource::Tablebase => "tablebase",
                SearchSource::Search => "search",
            };

            Ok(Json(BestMoveResponse {
                status: "ok",
                best_move: Some(to_dto(&best)),
                score: Some(result.score),
                score_type: Some(score_type),
                mate_in,
                depth: Some(result.depth),
                nodes: Some(result.nodes),
                source: Some(source),
                proven: Some(result.proven),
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
                source: Some("search"),
                proven: Some(false),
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
            source: Some("search"),
            proven: Some(false),
            reason: Some("no legal moves".to_string()),
        })),
    }
}
