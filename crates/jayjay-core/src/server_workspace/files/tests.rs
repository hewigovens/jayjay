use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::time::Duration;

use jj_server_proto::backend::backend_service_server::{BackendService, BackendServiceServer};
use jj_server_proto::backend::{
    Commit, File, ReadCommitRequest, ReadCommitResponse, ReadFileRequest, ReadFileResponse,
    ReadTreeRequest, ReadTreeResponse, TreeEntry, TreeValue, tree_value::Value,
};
use tonic::codegen::BoxStream;
use tonic::transport::Server;
use tonic::{Request, Response, Status};

use super::super::test_server::serve;

const DIRS: u8 = 30;

#[derive(Default)]
struct Reads {
    active: AtomicUsize,
    peak: AtomicUsize,
    total: AtomicUsize,
}

impl Reads {
    async fn delay(&self) {
        self.total.fetch_add(1, SeqCst);
        self.peak
            .fetch_max(self.active.fetch_add(1, SeqCst) + 1, SeqCst);
        tokio::time::sleep(Duration::from_millis(20)).await;
        self.active.fetch_sub(1, SeqCst);
    }

    fn take(&self) -> (usize, usize) {
        (self.total.swap(0, SeqCst), self.peak.swap(0, SeqCst))
    }
}

/// Every directory `dNN` holds one file that differs between the two sides, and an ID starts with its side.
struct SlowBackend {
    after: Vec<u8>,
    trees: Arc<Reads>,
    files: Arc<Reads>,
}

#[tonic::async_trait]
impl BackendService for SlowBackend {
    async fn read_commit(
        &self,
        request: Request<ReadCommitRequest>,
    ) -> Result<Response<ReadCommitResponse>, Status> {
        let commit_id = request.into_inner().commit_id;
        let side = u8::from(commit_id == self.after);
        Ok(Response::new(ReadCommitResponse {
            commit: Some(Commit {
                commit_id,
                parent_commit_ids: vec![b"parent".to_vec()],
                root_tree_id: vec![vec![side]],
                ..Default::default()
            }),
        }))
    }

    async fn read_tree(
        &self,
        request: Request<ReadTreeRequest>,
    ) -> Result<Response<ReadTreeResponse>, Status> {
        self.trees.delay().await;
        let entry = |name: String, value| TreeEntry {
            name,
            value: Some(TreeValue { value: Some(value) }),
        };
        let id = request.into_inner().tree_id;
        let entries = if let [side] = id[..] {
            (0..DIRS)
                .map(|dir| entry(format!("d{dir:02}"), Value::TreeId(vec![side, dir])))
                .collect()
        } else {
            let file = File {
                id,
                ..Default::default()
            };
            vec![entry("file".to_owned(), Value::File(file))]
        };
        Ok(Response::new(ReadTreeResponse {
            entries,
            ..Default::default()
        }))
    }

    async fn read_file(
        &self,
        request: Request<ReadFileRequest>,
    ) -> Result<Response<BoxStream<ReadFileResponse>>, Status> {
        self.files.delay().await;
        let chunk = format!("{:?}", request.into_inner().file_id).into_bytes();
        let chunks = futures::stream::iter([Ok(ReadFileResponse { chunk })]);
        Ok(Response::new(Box::pin(chunks)))
    }
}

#[test]
fn trees_and_contents_load_concurrently_within_the_request_limit() {
    let fixture = jj_test::LinearFixture::build();
    let graph = crate::Repo::open(&fixture.path)
        .unwrap()
        .log_graph("@")
        .unwrap();
    let rev = graph[0].change.commit_id.id.clone();
    let (trees, files) = <(Arc<Reads>, Arc<Reads>)>::default();
    let backend = SlowBackend {
        after: hex::decode(&rev).unwrap(),
        trees: trees.clone(),
        files: files.clone(),
    };
    let services = Server::builder().add_service(BackendServiceServer::new(backend));
    let (workspace, _) = serve(&fixture.path, services);
    *workspace.graph.lock().unwrap() = graph;

    let detail = workspace.detail(&rev, true).unwrap();
    let expected: Vec<_> = (0..DIRS)
        .map(|dir| {
            let side = |side: u8| Some(format!("[{side}, {dir}]"));
            (format!("d{dir:02}/file"), side(0), side(1))
        })
        .collect();
    let loaded: Vec<_> = detail
        .diff
        .into_iter()
        .map(|hunk| (hunk.path, hunk.old.content, hunk.new.content))
        .collect();
    assert_eq!(loaded, expected);
    for (reads, expected_total) in [(&trees, 62), (&files, 60)] {
        let (total, peak) = reads.take();
        assert_eq!(total, expected_total);
        assert!((3..=8).contains(&peak), "{peak} reads at once");
    }

    workspace.file(&rev, "d07/file").unwrap();
    assert_eq!(trees.take(), (4, 2), "only the directories on the path");
    assert_eq!(files.take(), (2, 2), "both sides together");
}
