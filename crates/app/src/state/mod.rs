//! Presentation state: plain Rust, no GPUI. Turns use-case/domain results into
//! rows and strings the views render. Business rules stay in `domain` /
//! `application`; this layer only adapts and formats.
pub mod asset_list;
pub mod format;
pub mod naming;
pub mod paths;
pub mod preview;
pub mod process;
