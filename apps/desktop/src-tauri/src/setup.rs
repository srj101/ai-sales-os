use crate::events::spawn_event_bridge;
use crate::state::AppState;
use application::AppServices;
use tauri::Manager;

pub async fn init_services() -> Result<AppState, String> {
    let services = AppServices::boot_production()
        .await
        .map_err(|e| format!("failed to boot AI Sales OS services: {e}"))?;
    Ok(AppState::new(services))
}

pub fn attach_event_bridge(app: &tauri::App) {
    let state = app.state::<AppState>();
    spawn_event_bridge(app.handle().clone(), state.services.bus.clone());
}
