#[path = "../../backend.rs"]
mod backend;
mod device;
mod wire;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

export_backend!(device::session::dispatch);
