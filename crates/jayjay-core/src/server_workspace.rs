pub(crate) mod dispatch;
mod files;
mod graph;
mod revset;
#[cfg(test)]
mod test_server;

use std::fs;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use jj_local_working_copy::protos::local_working_copy::Checkout;
use jj_server_proto::backend::backend_service_client::BackendServiceClient;
use jj_server_proto::v1::{QueryRequest, QueryResponse, workspaces_client::WorkspacesClient};
use prost::Message as _;
use serde::Deserialize;
use tokio::runtime::Runtime;
use tokio::sync::OnceCell;
use tonic::Request;
use tonic::transport::{Channel, ClientTlsConfig, Endpoint};
use url::Url;

use crate::{GraphEntry, JayError, JayResult};

const RPC_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_GRPC_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Deserialize)]
struct ServerConfig {
    server_url: String,
    repo_id: String,
    project_id: Option<String>,
}

pub struct ServerWorkspace {
    endpoint: Url,
    runtime: Runtime,
    channel: OnceCell<Channel>,
    pub(crate) path: PathBuf,
    pub(crate) store_path: PathBuf,
    pub(crate) name: String,
    repo_id: String,
    project_id: String,
    graph: Mutex<Vec<GraphEntry>>,
}

impl ServerWorkspace {
    pub(crate) fn open(root: PathBuf, store: PathBuf) -> JayResult<Self> {
        let config: ServerConfig = toml::from_str(
            &fs::read_to_string(store.join("config.toml")).map_err(JayError::internal)?,
        )
        .map_err(JayError::internal)?;
        let checkout =
            fs::read(root.join(".jj/working_copy/checkout")).map_err(JayError::internal)?;
        let name = Checkout::decode(checkout.as_slice())
            .map_err(JayError::internal)?
            .workspace_name;
        let name = if name.is_empty() { "default" } else { &name };
        let endpoint = Url::parse(&config.server_url).map_err(JayError::internal)?;
        if !matches!(endpoint.scheme(), "http" | "https")
            || !endpoint.username().is_empty()
            || endpoint.password().is_some()
            || endpoint.query().is_some()
            || endpoint.fragment().is_some()
        {
            return Err(JayError::internal("Invalid JJ Server endpoint"));
        }
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .map_err(JayError::internal)?;
        Ok(Self {
            endpoint,
            runtime,
            channel: OnceCell::new(),
            path: root,
            store_path: store.parent().unwrap().to_owned(),
            name: name.to_owned(),
            project_id: config.project_id.unwrap_or_else(|| config.repo_id.clone()),
            repo_id: config.repo_id,
            graph: Mutex::default(),
        })
    }

    fn run<T>(&self, read: impl Future<Output = JayResult<T>>) -> JayResult<T> {
        self.runtime.block_on(read)
    }

    async fn channel(&self) -> JayResult<Channel> {
        self.channel
            .get_or_try_init(|| self.connect())
            .await
            .cloned()
    }

    async fn connect(&self) -> JayResult<Channel> {
        let endpoint = Endpoint::from_shared(self.endpoint.to_string())
            .map_err(JayError::internal)?
            .connect_timeout(RPC_TIMEOUT)
            .timeout(RPC_TIMEOUT);
        let endpoint = if self.endpoint.scheme() == "https" {
            endpoint
                .tls_config(ClientTlsConfig::new().with_webpki_roots())
                .map_err(JayError::internal)?
        } else {
            endpoint
        };
        endpoint.connect().await.map_err(JayError::internal)
    }

    fn request<T>(&self, message: T) -> JayResult<Request<T>> {
        let mut request = Request::new(message);
        request.set_timeout(RPC_TIMEOUT);
        // A workspace supplies its own endpoint, so bind ambient credentials to an explicitly trusted URL.
        if std::env::var("JAYJAY_JJ_SERVER_URL")
            .ok()
            .and_then(|s| Url::parse(&s).ok())
            .as_ref()
            == Some(&self.endpoint)
            && let Ok(token) = std::env::var("JJ_SERVER_CLIENT_AUTH_TOKEN")
        {
            if self.endpoint.scheme() != "https"
                && !self.endpoint.host().is_some_and(|h| match h {
                    url::Host::Ipv4(ip) => ip.is_loopback(),
                    url::Host::Ipv6(ip) => ip.is_loopback(),
                    url::Host::Domain(_) => false,
                })
            {
                return Err(JayError::internal(
                    "JJ Server credentials require HTTPS or a loopback address",
                ));
            }
            let mut value = format!("Bearer {token}")
                .parse::<tonic::metadata::MetadataValue<_>>()
                .map_err(|_| JayError::internal("Invalid JJ Server credential"))?;
            value.set_sensitive(true);
            request.metadata_mut().insert("authorization", value);
        }
        Ok(request)
    }

    async fn backend(&self) -> JayResult<BackendServiceClient<Channel>> {
        Ok(BackendServiceClient::new(self.channel().await?)
            .max_decoding_message_size(MAX_GRPC_MESSAGE_BYTES))
    }

    async fn query_log(&self, revset: &str) -> JayResult<QueryResponse> {
        let request = self.request(QueryRequest {
            workspace_id: format!("{}/{}", self.repo_id, self.name),
            command: "log".to_owned(),
            args: [
                "--no-graph",
                "-r",
                revset,
                "--limit",
                "200",
                "-T",
                "commit_id",
            ]
            .map(str::to_owned)
            .into(),
            max_bytes: 1024 * 1024,
            ..Default::default()
        })?;
        let response = WorkspacesClient::new(self.channel().await?)
            .max_decoding_message_size(MAX_GRPC_MESSAGE_BYTES)
            .query(request)
            .await
            .map_err(JayError::internal)?
            .into_inner();
        if response.exit_code != 0 {
            return Err(JayError::internal(response.output));
        }
        if response.truncated {
            return Err(JayError::internal("JJ Server truncated the query result"));
        }
        Ok(response)
    }
}
