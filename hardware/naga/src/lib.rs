#[path = "../../backend.rs"]
mod backend;
export_role!(b"mouse___");
mod art;
mod button_map;
mod protocol;
mod wire;
export_backend!(protocol::dispatch);
