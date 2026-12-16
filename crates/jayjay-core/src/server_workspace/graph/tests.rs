use std::sync::atomic::Ordering;

use jj_server_proto::op_store::{
    self as op,
    op_store_service_server::{OpStoreService, OpStoreServiceServer},
};
use tonic::transport::Server;
use tonic::{Request, Response, Status};

use super::super::test_server::serve;

struct LargeView;

#[tonic::async_trait]
impl OpStoreService for LargeView {
    async fn read_operation(
        &self,
        _: Request<op::ReadOperationRequest>,
    ) -> Result<Response<op::ReadOperationResponse>, Status> {
        Ok(Response::new(op::ReadOperationResponse {
            operation: Some(op::Operation::default()),
        }))
    }

    async fn read_view(
        &self,
        _: Request<op::ReadViewRequest>,
    ) -> Result<Response<op::ReadViewResponse>, Status> {
        let view = op::View {
            head_ids: vec![vec![1; 32]; 130_000],
            ..Default::default()
        };
        Ok(Response::new(op::ReadViewResponse {
            view: Some(view),
            ..Default::default()
        }))
    }
}

#[test]
fn large_views_share_one_connection_across_reads() {
    let fixture = jj_test::LinearFixture::build();
    let services = Server::builder().add_service(OpStoreServiceServer::new(LargeView));
    let (workspace, connections) = serve(&fixture.path, services);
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
