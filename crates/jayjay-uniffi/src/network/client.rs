use std::sync::Arc;

use jayjay_network::{Auth, DEFAULT_TEXT_CAP, Request, Response};

use super::{HttpTransport, NetworkError};

#[derive(uniffi::Object)]
pub struct NetworkClient {
    transport: Arc<dyn HttpTransport>,
}

#[uniffi::export]
impl NetworkClient {
    #[uniffi::constructor]
    pub fn new(transport: Arc<dyn HttpTransport>) -> Arc<Self> {
        Arc::new(Self { transport })
    }

    pub async fn fetch(&self, request: Request) -> Result<Response, NetworkError> {
        let max_bytes = request.max_response_bytes;
        let response = self.transport.fetch(request).await?;
        Ok(response.capped(max_bytes))
    }

    pub async fn get_text(
        &self,
        url: String,
        authorization: Option<String>,
    ) -> Result<String, NetworkError> {
        let request = Request::get(url, DEFAULT_TEXT_CAP, &Auth::authorization(authorization));
        let response = self.fetch(request).await?;
        response.into_text(DEFAULT_TEXT_CAP).map_err(Into::into)
    }

    pub async fn get_bytes(
        &self,
        url: String,
        max_bytes: u32,
        authorization: Option<String>,
    ) -> Result<Vec<u8>, NetworkError> {
        let request = Request::get(url, max_bytes, &Auth::authorization(authorization));
        let response = self.fetch(request).await?;
        response.into_bytes(max_bytes).map_err(Into::into)
    }
}
