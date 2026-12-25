//! Worker results are applied only to the request that initiated them.
use super::navigation::{RequestKind, RequestToken, Requests};
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadState<T> {
    Unconfigured,
    Loading,
    Ready(T),
    Failed(String),
}
pub struct Loader<T> {
    pub state: LoadState<T>,
    requests: Requests,
}
impl<T> Default for Loader<T> {
    fn default() -> Self {
        Self {
            state: LoadState::Unconfigured,
            requests: Requests::default(),
        }
    }
}
impl<T> Loader<T> {
    pub fn begin(&mut self) -> RequestToken {
        self.state = LoadState::Loading;
        self.requests.begin(RequestKind::Library)
    }
    pub fn switch_library(&mut self) -> RequestToken {
        self.requests.switch_library();
        self.begin()
    }
    pub(super) fn accepts(&self, token: RequestToken) -> bool {
        self.requests.accepts(token)
    }
    pub fn complete(&mut self, token: RequestToken, result: Result<Option<T>, String>) -> bool {
        if !self.requests.accepts(token) {
            return false;
        }
        self.state = match result {
            Ok(Some(value)) => LoadState::Ready(value),
            Ok(None) => LoadState::Unconfigured,
            Err(error) => LoadState::Failed(error),
        };
        true
    }
}
