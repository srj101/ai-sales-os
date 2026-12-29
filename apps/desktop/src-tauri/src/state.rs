use application::AppServices;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub services: Arc<AppServices>,
}

impl AppState {
    pub fn new(services: AppServices) -> Self {
        Self {
            services: Arc::new(services),
        }
    }
}
