#[path = "../../backend.rs"]
mod backend;
export_role!(b"mouse___");
mod protocol;
mod wire;
export_backend!(protocol::dispatch);
