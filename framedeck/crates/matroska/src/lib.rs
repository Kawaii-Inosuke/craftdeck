//! Matroska (MKV) and WebM demuxer and muxer: a re-export of [`dojo_media::matroska`] from
//! dojo-libs. Supported elements and limitations are in the dojo-media README.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable))]

pub use dojo_media::matroska::*;
