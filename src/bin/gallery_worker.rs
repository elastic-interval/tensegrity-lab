//! A gallery piece's web worker (`gallery::worker`): on the web only.

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    #[cfg(target_arch = "wasm32")]
    tensegrity_lab::gallery::worker::serve();
}

fn main() {}
