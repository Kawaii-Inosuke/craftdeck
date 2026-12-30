//! Golden-image tests for Video's renderer (test-only crate; the library is empty).
//!
//! `tests/golden.rs` builds small procedural projects (no media files), renders one frame of each
//! through the CPU reference compositor (`videokit-render`) and compares it with a committed PNG
//! in `goldens/` using `videokit_testkit::golden`. The same scenes are composited on the GPU
//! (`videokit-gpu`) when an adapter is available and compared with the CPU result.
//!
//! Regenerate references with `VIDEOKIT_BLESS=1 cargo test -p videokit-golden`.
