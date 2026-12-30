//! The dojo_video91 libraries in one dependency. Turn on one feature per crate and `ui` for their
//! egui side; import through `dojo_video91::<crate>`.
#![warn(missing_docs)]

pub mod egui_fork;

#[cfg(all(feature = "ui-system_fonts", target_arch = "wasm32"))]
compile_error!("`ui-system_fonts` is desktop-only: the system font index needs fontique, which has no web build");
#[cfg(feature = "aaf")]
pub use dojo_aaf as aaf;
#[cfg(feature = "aep")]
pub use dojo_aep as aep;
#[cfg(feature = "affinity")]
pub use dojo_affinity as affinity;
#[cfg(feature = "ai")]
pub use dojo_ai as ai;
#[cfg(feature = "ai-core")]
pub use dojo_ai_core as ai_core;
#[cfg(feature = "android-res")]
pub use dojo_android_res as android_res;
#[cfg(feature = "anidojo-format")]
pub use dojo_anidojo_format as anidojo_format;
#[cfg(feature = "asr")]
pub use dojo_asr as asr;
#[cfg(feature = "assuan")]
pub use dojo_assuan as assuan;
#[cfg(feature = "atomic")]
pub use dojo_atomic as atomic;
#[cfg(feature = "audio")]
pub use dojo_audio as audio;
#[cfg(feature = "audio-dsp")]
pub use dojo_audio_dsp as audio_dsp;
#[cfg(feature = "automation")]
pub use dojo_automation as automation;
#[cfg(feature = "avid-media-composer")]
pub use dojo_avid_media_composer as avid_media_composer;
pub use dojo_behavior as behavior;
#[cfg(feature = "ber")]
pub use dojo_ber as ber;
#[cfg(feature = "browse")]
pub use dojo_browse as browse;
#[cfg(feature = "captions")]
pub use dojo_captions as captions;
#[cfg(feature = "cdr")]
pub use dojo_cdr as cdr;
#[cfg(feature = "cfb")]
pub use dojo_cfb as cfb;
#[cfg(feature = "cloud")]
pub use dojo_cloud as cloud;
#[cfg(feature = "cloud-local")]
pub use dojo_cloud_local as cloud_local;
#[cfg(feature = "cloud-ui")]
pub use dojo_cloud_ui as cloud_ui;
#[cfg(feature = "cms")]
pub use dojo_cms as cms;
#[cfg(feature = "codepage")]
pub use dojo_codepage as codepage;
#[cfg(feature = "color")]
pub use dojo_color as color;
#[cfg(feature = "color-transform")]
pub use dojo_color_transform as color_transform;
#[cfg(feature = "color-ui")]
pub use dojo_color_ui as color_ui;
#[cfg(feature = "control")]
pub use dojo_control as control;
#[cfg(feature = "control-protocol")]
pub use dojo_control_protocol as control_protocol;
#[cfg(feature = "crop-geom")]
pub use dojo_crop_geom as crop_geom;
#[cfg(feature = "crs")]
pub use dojo_crs as crs;
#[cfg(feature = "crw")]
pub use dojo_crw as crw;
#[cfg(feature = "csv")]
pub use dojo_csv as csv;
#[cfg(feature = "dav")]
pub use dojo_dav as dav;
#[cfg(feature = "dds")]
pub use dojo_dds as dds;
#[cfg(feature = "deckdojo-format")]
pub use dojo_deckdojo_format as deckdojo_format;
#[cfg(feature = "designdojo-format")]
pub use dojo_designdojo_format as designdojo_format;
#[cfg(feature = "develop")]
pub use dojo_develop as develop;
#[cfg(feature = "develop-model")]
pub use dojo_develop_model as develop_model;
#[cfg(feature = "dex")]
pub use dojo_dex as dex;
#[cfg(feature = "dialogs")]
pub use dojo_dialogs as dialogs;
#[cfg(feature = "doc")]
pub use dojo_doc as doc;
#[cfg(feature = "doc-binary")]
pub use dojo_doc_binary as doc_binary;
#[cfg(feature = "docpath")]
pub use dojo_docpath as docpath;
#[cfg(feature = "document-bundle")]
pub use dojo_document_bundle as document_bundle;
#[cfg(feature = "docx")]
pub use dojo_docx as docx;
#[cfg(feature = "dpx")]
pub use dojo_dpx as dpx;
#[cfg(feature = "draw")]
pub use dojo_draw as draw;
#[cfg(feature = "drawingml")]
pub use dojo_drawingml as drawingml;
#[cfg(feature = "dwg")]
pub use dojo_dwg as dwg;
#[cfg(feature = "dxf")]
pub use dojo_dxf as dxf;
#[cfg(feature = "ease")]
pub use dojo_ease as ease;
#[cfg(feature = "ecproj-format")]
pub use dojo_ecproj_format as ecproj_format;
#[cfg(feature = "elf")]
pub use dojo_elf as elf;
#[cfg(feature = "embroidery")]
pub use dojo_embroidery as embroidery;
#[cfg(feature = "eps")]
pub use dojo_eps as eps;
#[cfg(feature = "epub")]
pub use dojo_epub as epub;
#[cfg(feature = "esign")]
pub use dojo_esign as esign;
#[cfg(feature = "evm")]
pub use dojo_evm as evm;
#[cfg(feature = "ews")]
pub use dojo_ews as ews;
#[cfg(feature = "exr")]
pub use dojo_exr as exr;
#[cfg(feature = "fcproj-format")]
pub use dojo_fcproj_format as fcproj_format;
#[cfg(feature = "fig")]
pub use dojo_fig as fig;
#[cfg(feature = "figdojo-format")]
pub use dojo_figdojo_format as figdojo_format;
#[cfg(feature = "figma-rest")]
pub use dojo_figma_rest as figma_rest;
#[cfg(feature = "file-formats")]
pub use dojo_file_formats as file_formats;
#[cfg(feature = "file-import")]
pub use dojo_file_import as file_import;
#[cfg(feature = "fill-blend")]
pub use dojo_fill_blend as fill_blend;
#[cfg(feature = "flags")]
pub use dojo_flags as flags;
#[cfg(feature = "flow")]
pub use dojo_flow as flow;
#[cfg(feature = "font-catalog")]
pub use dojo_font_catalog as font_catalog;
#[cfg(feature = "font-features")]
pub use dojo_font_features as font_features;
#[cfg(feature = "font-info")]
pub use dojo_font_info as font_info;
#[cfg(feature = "font-manager")]
pub use dojo_font_manager as font_manager;
#[cfg(feature = "font-os-windows")]
pub use dojo_font_os_windows as font_os_windows;
#[cfg(feature = "font-store")]
pub use dojo_font_store as font_store;
#[cfg(feature = "font-subset")]
pub use dojo_font_subset as font_subset;
#[cfg(feature = "format")]
pub use dojo_format as format;
#[cfg(feature = "frame")]
pub use dojo_frame as frame;
#[cfg(feature = "gainmap")]
pub use dojo_gainmap as gainmap;
#[cfg(feature = "gcode")]
pub use dojo_gcode as gcode;
#[cfg(feature = "geom")]
pub use dojo_geom as geom;
#[cfg(feature = "gif")]
pub use dojo_gif as gif;
#[cfg(feature = "gpu")]
pub use dojo_gpu as gpu;
#[cfg(feature = "gpu-device")]
pub use dojo_gpu_device as gpu_device;
#[cfg(feature = "gpu-null")]
pub use dojo_gpu_null as gpu_null;
#[cfg(feature = "gpu-providers")]
pub use dojo_gpu_providers as gpu_providers;
#[cfg(feature = "gpu-wgpu")]
pub use dojo_gpu_wgpu as gpu_wgpu;
#[cfg(feature = "gpu-yuv")]
pub use dojo_gpu_yuv as gpu_yuv;
#[cfg(feature = "griddojo-format")]
pub use dojo_griddojo_format as griddojo_format;
#[cfg(feature = "gzip")]
pub use dojo_gzip as gzip;
#[cfg(feature = "har")]
pub use dojo_har as har;
#[cfg(feature = "hdr")]
pub use dojo_hdr as hdr;
#[cfg(feature = "heif")]
pub use dojo_heif as heif;
pub use dojo_host as host;
#[cfg(feature = "html")]
pub use dojo_html as html;
#[cfg(feature = "http-url")]
pub use dojo_http_url as http_url;
pub use dojo_i18n as i18n;
#[cfg(feature = "i18n-build")]
pub use dojo_i18n_build as i18n_build;
#[cfg(feature = "ical")]
pub use dojo_ical as ical;
#[cfg(feature = "idml")]
pub use dojo_idml as idml;
#[cfg(feature = "image-codecs")]
pub use dojo_image_codecs as image_codecs;
#[cfg(feature = "imaging")]
pub use dojo_imaging as imaging;
#[cfg(feature = "indd")]
pub use dojo_indd as indd;
#[cfg(feature = "insv")]
pub use dojo_insv as insv;
#[cfg(feature = "ipc")]
pub use dojo_ipc as ipc;
#[cfg(feature = "ipp")]
pub use dojo_ipp as ipp;
#[cfg(feature = "java-class")]
pub use dojo_java_class as java_class;
#[cfg(feature = "jmap")]
pub use dojo_jmap as jmap;
#[cfg(feature = "jpeg")]
pub use dojo_jpeg as jpeg;
#[cfg(feature = "jsonc")]
pub use dojo_jsonc as jsonc;
#[cfg(feature = "jsonrpc")]
pub use dojo_jsonrpc as jsonrpc;
#[cfg(feature = "jxl")]
pub use dojo_jxl as jxl;
#[cfg(feature = "keymap")]
pub use dojo_keymap as keymap;
#[cfg(feature = "kiwi")]
pub use dojo_kiwi as kiwi;
#[cfg(feature = "kra")]
pub use dojo_kra as kra;
#[cfg(feature = "latex")]
pub use dojo_latex as latex;
#[cfg(feature = "layers")]
pub use dojo_layers as layers;
#[cfg(feature = "lottie")]
pub use dojo_lottie as lottie;
#[cfg(feature = "macho")]
pub use dojo_macho as macho;
#[cfg(feature = "markdown")]
pub use dojo_markdown as markdown;
#[cfg(feature = "material-graph")]
pub use dojo_material_graph as material_graph;
#[cfg(feature = "materialx")]
pub use dojo_materialx as materialx;
#[cfg(feature = "math")]
pub use dojo_math as math;
#[cfg(feature = "mcmat")]
pub use dojo_mcmat as mcmat;
#[cfg(feature = "mcp")]
pub use dojo_mcp as mcp;
#[cfg(feature = "mcp-server")]
pub use dojo_mcp_server as mcp_server;
#[cfg(feature = "media")]
pub use dojo_media as media;
#[cfg(feature = "media-catalog")]
pub use dojo_media_catalog as media_catalog;
#[cfg(feature = "media-source")]
pub use dojo_media_source as media_source;
#[cfg(feature = "menu")]
pub use dojo_menu as menu;
#[cfg(feature = "mesh")]
pub use dojo_mesh as mesh;
#[cfg(feature = "mesh-ops")]
pub use dojo_mesh_ops as mesh_ops;
#[cfg(feature = "metadata")]
pub use dojo_metadata as metadata;
#[cfg(feature = "metafile")]
pub use dojo_metafile as metafile;
#[cfg(feature = "midi")]
pub use dojo_midi as midi;
#[cfg(feature = "mime")]
pub use dojo_mime as mime;
#[cfg(feature = "naming")]
pub use dojo_naming as naming;
#[cfg(feature = "nest")]
pub use dojo_nest as nest;
#[cfg(feature = "nightly")]
pub use dojo_nightly as nightly;
#[cfg(feature = "odf")]
pub use dojo_odf as odf;
#[cfg(feature = "ods")]
pub use dojo_ods as ods;
#[cfg(feature = "offcrypto")]
pub use dojo_offcrypto as offcrypto;
#[cfg(feature = "opc")]
pub use dojo_opc as opc;
#[cfg(feature = "openpgp")]
pub use dojo_openpgp as openpgp;
#[cfg(feature = "ora")]
pub use dojo_ora as ora;
#[cfg(feature = "pages")]
pub use dojo_pages as pages;
#[cfg(feature = "palette")]
pub use dojo_palette as palette;
#[cfg(feature = "pathops")]
pub use dojo_pathops as pathops;
#[cfg(feature = "pbr")]
pub use dojo_pbr as pbr;
#[cfg(feature = "pcap")]
pub use dojo_pcap as pcap;
#[cfg(feature = "pdojo-bundle")]
pub use dojo_pdojo_bundle as pdojo_bundle;
#[cfg(feature = "pdojo-format")]
pub use dojo_pdojo_format as pdojo_format;
#[cfg(feature = "pdf")]
pub use dojo_pdf as pdf;
#[cfg(feature = "pdn")]
pub use dojo_pdn as pdn;
#[cfg(feature = "pe")]
pub use dojo_pe as pe;
#[cfg(feature = "penpot")]
pub use dojo_penpot as penpot;
#[cfg(feature = "pkcs7")]
pub use dojo_pkcs7 as pkcs7;
#[cfg(feature = "platform")]
pub use dojo_platform as platform;
#[cfg(feature = "plist")]
pub use dojo_plist as plist;
#[cfg(feature = "plotter")]
pub use dojo_plotter as plotter;
#[cfg(feature = "png")]
pub use dojo_png as png;
#[cfg(feature = "ppt-binary")]
pub use dojo_ppt_binary as ppt_binary;
#[cfg(feature = "pptx")]
pub use dojo_pptx as pptx;
#[cfg(feature = "prc")]
pub use dojo_prc as prc;
#[cfg(feature = "prepress")]
pub use dojo_prepress as prepress;
#[cfg(feature = "press-print")]
pub use dojo_press_print as press_print;
#[cfg(feature = "preview-policy")]
pub use dojo_preview_policy as preview_policy;
#[cfg(feature = "print")]
pub use dojo_print as print;
#[cfg(feature = "proof")]
pub use dojo_proof as proof;
#[cfg(feature = "proto")]
pub use dojo_proto as proto;
#[cfg(feature = "prproj")]
pub use dojo_prproj as prproj;
#[cfg(feature = "ps")]
pub use dojo_ps as ps;
#[cfg(feature = "psd")]
pub use dojo_psd as psd;
#[cfg(feature = "pst")]
pub use dojo_pst as pst;
#[cfg(feature = "quit")]
pub use dojo_quit as quit;
#[cfg(feature = "raster-codecs")]
pub use dojo_raster_codecs as raster_codecs;
#[cfg(feature = "raster3d")]
pub use dojo_raster3d as raster3d;
#[cfg(feature = "raw")]
pub use dojo_raw as raw;
#[cfg(feature = "review")]
pub use dojo_review as review;
#[cfg(feature = "rtf")]
pub use dojo_rtf as rtf;
#[cfg(feature = "sbs")]
pub use dojo_sbs as sbs;
#[cfg(feature = "scopes")]
pub use dojo_scopes as scopes;
#[cfg(feature = "score")]
pub use dojo_score as score;
#[cfg(feature = "sdojo-format")]
pub use dojo_sdojo_format as sdojo_format;
#[cfg(feature = "settings")]
pub use dojo_settings as settings;
#[cfg(feature = "sf2")]
pub use dojo_sf2 as sf2;
#[cfg(feature = "shared-vec")]
pub use dojo_shared_vec as shared_vec;
#[cfg(feature = "sheet")]
pub use dojo_sheet as sheet;
#[cfg(feature = "shx")]
pub use dojo_shx as shx;
#[cfg(feature = "silhouette-studio")]
pub use dojo_silhouette_studio as silhouette_studio;
#[cfg(feature = "sketch")]
pub use dojo_sketch as sketch;
#[cfg(feature = "smime")]
pub use dojo_smime as smime;
#[cfg(feature = "snappy")]
pub use dojo_snappy as snappy;
#[cfg(feature = "sniff")]
pub use dojo_sniff as sniff;
#[cfg(feature = "sourcemap")]
pub use dojo_sourcemap as sourcemap;
#[cfg(feature = "sqlite")]
pub use dojo_sqlite as sqlite;
#[cfg(feature = "ssip")]
pub use dojo_ssip as ssip;
#[cfg(feature = "stencildojo-document")]
pub use dojo_stencildojo_document as stencildojo_document;
#[cfg(feature = "stencildojo-format")]
pub use dojo_stencildojo_format as stencildojo_format;
#[cfg(feature = "stream-codecs")]
pub use dojo_stream_codecs as stream_codecs;
#[cfg(feature = "suite-account")]
pub use dojo_suite_account as suite_account;
#[cfg(feature = "svg")]
pub use dojo_svg as svg;
#[cfg(feature = "table")]
pub use dojo_table as table;
#[cfg(feature = "tablet")]
pub use dojo_tablet as tablet;
#[cfg(feature = "tar")]
pub use dojo_tar as tar;
#[cfg(feature = "tdojo")]
pub use dojo_tdojo as tdojo;
#[cfg(feature = "text")]
pub use dojo_text as text;
#[cfg(feature = "texture")]
pub use dojo_texture as texture;
#[cfg(feature = "tga")]
pub use dojo_tga as tga;
pub use dojo_theme as theme;
#[cfg(feature = "theme-editor")]
pub use dojo_theme_editor as theme_editor;
#[cfg(feature = "theme-store")]
pub use dojo_theme_store as theme_store;
#[cfg(feature = "tiff")]
pub use dojo_tiff as tiff;
#[cfg(feature = "time")]
pub use dojo_time as time;
#[cfg(feature = "timeline")]
pub use dojo_timeline as timeline;
#[cfg(feature = "trace")]
pub use dojo_trace as trace;
#[cfg(feature = "tracked")]
pub use dojo_tracked as tracked;
#[cfg(feature = "ui")]
pub use dojo_ui as ui;
#[cfg(feature = "update")]
pub use dojo_update as update;
#[cfg(feature = "usd")]
pub use dojo_usd as usd;
#[cfg(feature = "vcard")]
pub use dojo_vcard as vcard;
#[cfg(feature = "vectordojo-format")]
pub use dojo_vectordojo_format as vectordojo_format;
#[cfg(feature = "vectordrawable")]
pub use dojo_vectordrawable as vectordrawable;
#[cfg(feature = "video")]
pub use dojo_video as video;
#[cfg(feature = "wasm")]
pub use dojo_wasm as wasm;
#[cfg(feature = "wayland")]
pub use dojo_wayland as wayland;
#[cfg(feature = "web-api")]
pub use dojo_web_api as web_api;
#[cfg(feature = "web-host")]
pub use dojo_web_host as web_host;
#[cfg(feature = "webp")]
pub use dojo_webp as webp;
#[cfg(feature = "window")]
pub use dojo_window as window;
#[cfg(feature = "wordmodel")]
pub use dojo_wordmodel as wordmodel;
#[cfg(feature = "xcf")]
pub use dojo_xcf as xcf;
#[cfg(feature = "xfa")]
pub use dojo_xfa as xfa;
#[cfg(feature = "xfdf")]
pub use dojo_xfdf as xfdf;
#[cfg(feature = "xfl")]
pub use dojo_xfl as xfl;
#[cfg(feature = "xls")]
pub use dojo_xls as xls;
#[cfg(feature = "xlsx")]
pub use dojo_xlsx as xlsx;
#[cfg(feature = "xml")]
pub use dojo_xml as xml;
#[cfg(feature = "y4m")]
pub use dojo_y4m as y4m;
#[cfg(feature = "zip")]
pub use dojo_zip as zip;
#[cfg(feature = "ui")]
pub use egui;

/// The types an app imports first: the host handle, a dialog stack, the dialog outcome and the theme
/// tokens.
pub mod prelude {
    pub use dojo_host::{AppInfo, Host, Section};
    pub use dojo_theme::Tokens;
    #[cfg(feature = "ui")]
    pub use dojo_ui::{contract::Outcome, dialog::DialogStack};
}

#[cfg(test)]
extern crate self as dojo_video91;

#[cfg(test)]
#[path = "../tests/main.rs"]
mod integration;
