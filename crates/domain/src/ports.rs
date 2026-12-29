use crate::{
    DiscoveredCompany, DiscoveryRequest, DomainResult, LlmRequest, LlmResponse, SendResult,
};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutboundEmailPayload {
    pub from_email: String,
    pub to_email: String,
    pub reply_to: Option<String>,
    pub subject: String,
    pub text_body: String,
    pub html_body: Option<String>,
    pub message_id_header: Option<String>,
}

#[async_trait]
pub trait LlmProvider: Send + Sync {
    fn name(&self) -> &str;
    async fn generate(&self, request: LlmRequest) -> DomainResult<LlmResponse>;
}

#[async_trait]
pub trait EmailProvider: Send + Sync {
    fn name(&self) -> &str;
    async fn send(&self, message: OutboundEmailPayload) -> DomainResult<SendResult>;
}

#[async_trait]
pub trait DiscoveryProvider: Send + Sync {
    fn name(&self) -> &str;
    async fn discover(&self, request: DiscoveryRequest) -> DomainResult<Vec<DiscoveredCompany>>;
}

pub trait SecretStore: Send + Sync {
    fn set_secret(&self, reference: &str, secret: &str) -> DomainResult<()>;
    fn get_secret(&self, reference: &str) -> DomainResult<Option<String>>;
    fn delete_secret(&self, reference: &str) -> DomainResult<()>;
}
