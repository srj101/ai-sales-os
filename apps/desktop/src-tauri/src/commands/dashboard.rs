use crate::state::AppState;
use domain::{ActivityFeedItem, CampaignMetric, DashboardSummary, PipelineMetric, ServiceOffering};
use tauri::State;

#[tauri::command]
pub async fn get_dashboard_summary(state: State<'_, AppState>) -> Result<DashboardSummary, String> {
    state
        .services
        .get_dashboard_summary()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_activity_feed(
    limit: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<ActivityFeedItem>, String> {
    state
        .services
        .get_activity_feed(limit.unwrap_or(25))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_services(state: State<'_, AppState>) -> Result<Vec<ServiceOffering>, String> {
    state
        .services
        .list_services()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_campaign_metrics(state: State<'_, AppState>) -> Result<Vec<CampaignMetric>, String> {
    state
        .services
        .get_campaign_metrics()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_pipeline_metrics(state: State<'_, AppState>) -> Result<Vec<PipelineMetric>, String> {
    state
        .services
        .get_pipeline_metrics()
        .await
        .map_err(|e| e.to_string())
}
