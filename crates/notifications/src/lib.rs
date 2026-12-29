use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppEvent {
    pub event: String,
    pub payload: serde_json::Value,
}

impl AppEvent {
    pub fn new(event: impl Into<String>, payload: serde_json::Value) -> Self {
        Self {
            event: event.into(),
            payload,
        }
    }
}

pub mod events {
    pub const JOB_CREATED: &str = "job:created";
    pub const JOB_STARTED: &str = "job:started";
    pub const JOB_PROGRESS: &str = "job:progress";
    pub const JOB_COMPLETED: &str = "job:completed";
    pub const JOB_FAILED: &str = "job:failed";
    pub const DISCOVERY_COMPANY_FOUND: &str = "discovery:company_found";
    pub const DISCOVERY_PROGRESS: &str = "discovery:progress";
    pub const RESEARCH_PROGRESS: &str = "research:progress";
    pub const RESEARCH_COMPLETED: &str = "research:completed";
    pub const EMAIL_APPROVED: &str = "email:approved";
    pub const EMAIL_SENT: &str = "email:sent";
    pub const EMAIL_BOUNCED: &str = "email:bounced";
    pub const EMAIL_REPLY_RECEIVED: &str = "email:reply_received";
    pub const CAMPAIGN_STATUS_CHANGED: &str = "campaign:status_changed";
    pub const INBOX_MESSAGE_RECEIVED: &str = "inbox:message_received";
    pub const SYSTEM_HEALTH_CHANGED: &str = "system:health_changed";
    pub const SYSTEM_PAUSED: &str = "system:paused";
    pub const SYSTEM_RESUMED: &str = "system:resumed";
}

#[derive(Clone)]
pub struct EventBus {
    tx: broadcast::Sender<AppEvent>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new(512)
    }
}

impl EventBus {
    pub fn new(capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(capacity);
        Self { tx }
    }

    pub fn emit(&self, event: impl Into<String>, payload: serde_json::Value) {
        let _ = self.tx.send(AppEvent::new(event, payload));
    }

    pub fn subscribe(&self) -> broadcast::Receiver<AppEvent> {
        self.tx.subscribe()
    }
}

pub trait SystemNotifier: Send + Sync {
    fn notify(&self, title: &str, body: &str);
}

#[derive(Default)]
pub struct TracingNotifier;

impl SystemNotifier for TracingNotifier {
    fn notify(&self, title: &str, body: &str) {
        tracing::info!(notification_title = title, notification_body = body, "system notification");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn broadcasts_events_to_subscribers() {
        let bus = EventBus::new(16);
        let mut rx = bus.subscribe();
        bus.emit(events::JOB_CREATED, serde_json::json!({ "job_id": "123" }));
        let ev = rx.recv().await.unwrap();
        assert_eq!(ev.event, "job:created");
        assert_eq!(ev.payload["job_id"], "123");
    }
}
