use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::TryStreamExt as _;
use jj_server_common::op_store::{
    self as op,
    op_store_service_server::{OpStoreService, OpStoreServiceServer},
};
use tokio::net::TcpListener;
use tonic::transport::{Server, server::TcpIncoming};
use tonic::{Request, Response, Status};

use super::ServerWorkspace;

type Reply<T> = Result<Response<T>, Status>;

struct LargeView;

#[tonic::async_trait]
impl OpStoreService for LargeView {
    async fn read_operation(
        &self,
        _: Request<op::ReadOperationRequest>,
    ) -> Reply<op::ReadOperationResponse> {
        Ok(Response::new(op::ReadOperationResponse {
            operation: Some(op::Operation::default()),
        }))
    }

    async fn read_view(&self, _: Request<op::ReadViewRequest>) -> Reply<op::ReadViewResponse> {
        let view = op::View {
            head_ids: vec![vec![1; 32]; 130_000],
            ..Default::default()
        };
        Ok(Response::new(op::ReadViewResponse {
            view: Some(view),
            ..Default::default()
        }))
    }

    async fn write_operation(
        &self,
        _: Request<op::WriteOperationRequest>,
    ) -> Reply<op::WriteOperationResponse> {
        Err(Status::unimplemented("unexpected RPC"))
    }

    async fn resolve_operation_prefix(
        &self,
        _: Request<op::ResolveOperationPrefixRequest>,
    ) -> Reply<op::ResolveOperationPrefixResponse> {
        Err(Status::unimplemented("unexpected RPC"))
    }

    async fn write_view(&self, _: Request<op::WriteViewRequest>) -> Reply<op::WriteViewResponse> {
        Err(Status::unimplemented("unexpected RPC"))
    }

    async fn get_op_heads(
        &self,
        _: Request<op::GetOpHeadsRequest>,
    ) -> Reply<op::GetOpHeadsResponse> {
        Err(Status::unimplemented("unexpected RPC"))
    }

    async fn update_op_heads(
        &self,
        _: Request<op::UpdateOpHeadsRequest>,
    ) -> Reply<op::UpdateOpHeadsResponse> {
        Err(Status::unimplemented("unexpected RPC"))
    }

    async fn reconcile_op_heads(
        &self,
        _: Request<op::ReconcileOpHeadsRequest>,
    ) -> Reply<op::ReconcileOpHeadsResponse> {
        Err(Status::unimplemented("unexpected RPC"))
    }

    async fn publish_operation(
        &self,
        _: Request<op::PublishOperationRequest>,
    ) -> Reply<op::PublishOperationResponse> {
        Err(Status::unimplemented("unexpected RPC"))
    }
}

#[test]
fn large_views_share_one_connection_across_reads() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let fixture = jj_test::LinearFixture::build();
    let store = fixture.path.join(".jj/repo/store");
    fs::write(store.join("type"), "jj_server").unwrap();
    fs::write(
        store.join("config.toml"),
        format!("server_url = 'http://{addr}'\nrepo_id = 'test'"),
    )
    .unwrap();
    let workspace = ServerWorkspace::open(fixture.path.clone(), store).unwrap();
    let connections = Arc::new(AtomicUsize::new(0));
    let accepted = connections.clone();
    workspace.runtime.spawn(async move {
        let listener = TcpListener::from_std(listener).unwrap();
        let incoming = TcpIncoming::from_listener(listener, true, None)
            .unwrap()
            .inspect_ok(move |_| {
                accepted.fetch_add(1, Ordering::Relaxed);
            });
        Server::builder()
            .add_service(OpStoreServiceServer::new(LargeView))
            .serve_with_incoming(incoming)
            .await
            .unwrap();
    });
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                let view = workspace.run(workspace.view("00")).unwrap();
                assert_eq!(view.head_ids.len(), 130_000);
            });
        }
    });
    assert_eq!(connections.load(Ordering::Relaxed), 1);
}
