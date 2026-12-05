//! The core's JavaScript interface. Converts values at the boundary and nothing else.

use wasm_bindgen::prelude::wasm_bindgen;

/// The core's version string.
#[wasm_bindgen]
pub fn version() -> String {
    annotation_station_core::VERSION.to_owned()
}
