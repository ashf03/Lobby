fn main() {
    let _ = lobby_sync::sync_crate_version();
    println!("lobby-server {}", env!("CARGO_PKG_VERSION"));
}
