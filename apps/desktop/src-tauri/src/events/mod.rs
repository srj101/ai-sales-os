use notifications::EventBus;
use tauri::{AppHandle, Emitter};

/// Bridges internal Rust `EventBus` messages to the Tauri frontend event channel.
pub fn spawn_event_bridge(app: AppHandle, bus: EventBus) {
    let mut rx = bus.subscribe();
    tauri::async_runtime::spawn(async move {
        while let Ok(ev) = rx.recv().await {
            if let Err(err) = app.emit(&ev.event, &ev.payload) {
                tracing::debug!(event = %ev.event, error = %err, "failed emitting tauri event");
            }
        }
    });
}
