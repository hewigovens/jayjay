#![allow(clippy::doc_lazy_continuation, clippy::too_many_lines)]

pub mod backend {
    tonic::include_proto!("jj_server.backend");
}

pub mod op_store {
    tonic::include_proto!("jj_server.op_store");
}

pub mod v1 {
    tonic::include_proto!("jj_server.v1");
}
