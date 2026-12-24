//! The native client: `cargo run -p dustline-client --release`.

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    dustline_client::run();
}
