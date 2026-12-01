//! Re-exports the timestamp helper so commands share one clock source with
//! the storage layer.

pub use clipforge_core::storage::now_ms;
