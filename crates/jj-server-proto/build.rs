use tonic_prost_build::Config;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut config = Config::new();
    config.protoc_executable(protoc_bin_vendored::protoc_bin_path()?);
    tonic_prost_build::configure()
        .build_transport(false)
        .generate_default_stubs(true)
        .compile_with_config(
            config,
            &[
                "proto/backend.proto",
                "proto/op_store.proto",
                "proto/jj_server/v1/workspaces.proto",
            ],
            &["proto"],
        )?;
    Ok(())
}
