#[path = "../../backend.rs"]
mod backend;
export_role!(b"headset_");
mod audio_identity;
mod description_wire;
mod metadata;
mod device;
mod identity;
mod wire;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

export_backend!(device::session::dispatch);
