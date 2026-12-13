#![cfg_attr(not(feature = "napi-bindings"), forbid(unsafe_code))]
#![deny(unsafe_code)]

pub mod core;
#[cfg(feature = "napi-bindings")]
mod napi_api;
