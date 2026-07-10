use axum::{
    extract::State,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use std::sync::Arc;

use crate::performance_manager::{PerformanceManager, RuntimeConfiguration};
use crate::benchmark::BenchmarkResult;

#[derive(Clone)]
pub struct PerformanceState {
    pub manager: Arc<PerformanceManager>,
}

pub fn create_performance_router(manager: Arc<PerformanceManager>) -> Router {
    let state = PerformanceState { manager };

    Router::new()
        .route("/status", get(status_handler))
        .route("/benchmark", post(benchmark_handler))
        .route("/recommend", post(recommend_handler))
        .route("/reset", post(reset_handler))
        .with_state(state)
}

#[derive(Deserialize)]
pub struct RecommendRequest {
    pub force_cpu: Option<bool>,
}

async fn status_handler(State(state): State<PerformanceState>) -> Json<RuntimeConfiguration> {
    let config = state.manager.generate_config(false);
    Json(config)
}

async fn benchmark_handler(State(state): State<PerformanceState>) -> Json<BenchmarkResult> {
    let result = state.manager.run_benchmark();
    Json(result)
}

async fn recommend_handler(
    State(state): State<PerformanceState>,
    Json(payload): Json<RecommendRequest>,
) -> Json<RuntimeConfiguration> {
    let config = state.manager.generate_config(payload.force_cpu.unwrap_or(false));
    Json(config)
}

async fn reset_handler(State(state): State<PerformanceState>) -> impl IntoResponse {
    state.manager.reset_benchmark();
    (axum::http::StatusCode::OK, "Benchmark reset successfully")
}
