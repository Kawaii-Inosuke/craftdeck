//! Prefix-preserving SVG path and numeric-list parsing is shared with dojo-svg.
//! App document budgets and geometry policy remain with the importer.

pub use dojo_svg::prefix_path::{MAX_PATH_ELEMENTS, numbers_bounded, parse_path_data, parse_path_data_bounded};
