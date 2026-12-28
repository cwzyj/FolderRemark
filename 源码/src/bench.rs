//! 性能基准：Release 只保留真实界面管线基准；慢速旧算法仅作 `#[cfg(test)]` 等价性预言机，不进正式二进制。

mod real_bench;
pub use real_bench::*;

#[cfg(test)]
mod legacy;
#[cfg(test)]
pub use legacy::{legacy_extract_tags, legacy_filter_note_items, make_bench_dataset};
