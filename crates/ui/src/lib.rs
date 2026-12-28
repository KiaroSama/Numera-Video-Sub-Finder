pub mod helpers;

#[cfg(any(target_arch = "wasm32", test))]
mod timeline_edit;
#[cfg(target_arch = "wasm32")]
mod timeline_editor;
#[cfg(target_arch = "wasm32")]
mod timeline_gestures;
#[cfg(any(target_arch = "wasm32", test))]
mod timeline_layers;
#[cfg(any(target_arch = "wasm32", test))]
mod timeline_viewport;

#[cfg(any(target_arch = "wasm32", test))]
mod source_admission;
#[cfg(test)]
mod source_admission_tests;

#[cfg(target_arch = "wasm32")]
mod canvas_tools;
#[cfg(target_arch = "wasm32")]
mod close_modal;
#[cfg(any(target_arch = "wasm32", test))]
mod donate_modal;
#[cfg(any(target_arch = "wasm32", test))]
mod hotkeys;
#[cfg(target_arch = "wasm32")]
mod player;
#[cfg(target_arch = "wasm32")]
mod player_media;
#[cfg(target_arch = "wasm32")]
mod player_transport;
#[cfg(target_arch = "wasm32")]
mod preferences_modal;
#[cfg(any(target_arch = "wasm32", test))]
mod project_save;
#[cfg(target_arch = "wasm32")]
mod review_qc;
#[cfg(any(target_arch = "wasm32", test))]
mod roi_editor;
#[cfg(any(target_arch = "wasm32", test))]
mod roi_geometry;
#[cfg(any(target_arch = "wasm32", test))]
mod rotate_tool;
#[cfg(any(target_arch = "wasm32", test))]
mod rulers;
#[cfg(target_arch = "wasm32")]
mod searchable_select;
#[cfg(any(target_arch = "wasm32", test))]
mod studio_state;
#[cfg(any(target_arch = "wasm32", test))]
mod thumbnail_queue;
#[cfg(target_arch = "wasm32")]
mod toolbar;
#[cfg(target_arch = "wasm32")]
mod tools_guide_modal;
#[cfg(target_arch = "wasm32")]
mod tooltip;
#[cfg(any(target_arch = "wasm32", test))]
mod transport;
#[cfg(any(target_arch = "wasm32", test))]
mod undo;
#[cfg(target_arch = "wasm32")]
mod update_banner;
#[cfg(any(target_arch = "wasm32", test))]
mod zoom_tool;

#[cfg(target_arch = "wasm32")]
mod app;
#[cfg(all(target_arch = "wasm32", feature = "e2e"))]
mod e2e;
#[cfg(target_arch = "wasm32")]
mod evidence;
#[cfg(target_arch = "wasm32")]
mod extract;
#[cfg(target_arch = "wasm32")]
mod glimm;
#[cfg(any(target_arch = "wasm32", test))]
mod glimm_resource;
#[cfg(any(target_arch = "wasm32", test))]
mod ipc;
#[cfg(any(target_arch = "wasm32", test))]
mod job_watch;
#[cfg(any(target_arch = "wasm32", test))]
mod language_search;
#[cfg(target_arch = "wasm32")]
mod languages;
#[cfg(any(target_arch = "wasm32", test))]
mod maintenance;
#[cfg(target_arch = "wasm32")]
mod menubar;
#[cfg(target_arch = "wasm32")]
mod models;
#[cfg(target_arch = "wasm32")]
mod review;
#[cfg(any(target_arch = "wasm32", test))]
mod state;
#[cfg(target_arch = "wasm32")]
mod visual_retry;
#[cfg(target_arch = "wasm32")]
mod workspace;

#[cfg(target_arch = "wasm32")]
pub fn run() {
    app::mount();
}
