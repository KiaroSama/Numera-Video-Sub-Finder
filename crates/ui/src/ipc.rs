use nvsf_core::{MediaInfo, Progress};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use wasm_bindgen::{JsCast, prelude::*};

fn arguments(value: &serde_json::Value) -> Result<JsValue, String> {
    value
        .serialize(&serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true))
        .map_err(|e| e.to_string())
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch)]
    async fn invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], catch)]
    async fn listen(event: &str, handler: &js_sys::Function) -> Result<JsValue, JsValue>;
}

pub async fn listen_event(
    event: &str,
    handler: &js_sys::Function,
) -> Result<Option<js_sys::Function>, String> {
    let Some(window) = web_sys::window() else {
        return Ok(None);
    };
    let tauri = js_sys::Reflect::get(&window, &JsValue::from_str("__TAURI__"))
        .unwrap_or(JsValue::UNDEFINED);
    if tauri.is_undefined() || tauri.is_null() {
        return Ok(None);
    }
    let event_ns =
        js_sys::Reflect::get(&tauri, &JsValue::from_str("event")).unwrap_or(JsValue::UNDEFINED);
    if event_ns.is_undefined() || event_ns.is_null() {
        return Ok(None);
    }
    let unlisten = listen(event, handler).await.map_err(error_text)?;
    Ok(unlisten.dyn_into::<js_sys::Function>().ok())
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn e2e_mode() -> bool {
    cfg!(feature = "e2e")
        || web_sys::window().is_some_and(|window| {
            js_sys::Reflect::get(&window, &"__NVSF_E2E__".into())
                .ok()
                .and_then(|value| value.as_bool())
                == Some(true)
        })
}

pub async fn call<T: DeserializeOwned>(
    command: &str,
    args: serde_json::Value,
) -> Result<T, String> {
    let args = arguments(&args)?;
    let value = invoke(command, args).await.map_err(error_text)?;
    serde_wasm_bindgen::from_value(value).map_err(|e| format!("Invalid native response: {e}"))
}

pub struct SourceFrame {
    pub url: String,
    pub time_ms: u64,
    pub duration_ms: u64,
}

pub async fn preview(
    token: &str,
    time_ms: u64,
    step: i8,
    fast: bool,
) -> Result<SourceFrame, String> {
    let mut args = serde_json::json!({"token": token, "timeMs": time_ms, "step": step});
    if fast {
        args["fast"] = true.into();
    }
    preview_command("preview_transport", args).await
}

pub(crate) async fn preview_thumbnail(source: &str, at_ms: u64) -> Result<SourceFrame, String> {
    preview_command(
        "preview_thumbnail",
        serde_json::json!({"token": source, "atMs": at_ms}),
    )
    .await
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn media_stream_url(token: &str) -> Option<String> {
    let window = web_sys::window()?;
    let tauri = js_sys::Reflect::get(&window, &"__TAURI__".into()).ok()?;
    let core = js_sys::Reflect::get(&tauri, &"core".into()).ok()?;
    let convert = js_sys::Reflect::get(&core, &"convertFileSrc".into())
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    convert
        .call2(&core, &token.into(), &"nvsf-media".into())
        .ok()?
        .as_string()
}

pub(crate) async fn take_startup_project() -> Result<Option<nvsf_core::Project>, String> {
    call("take_startup_project", serde_json::json!({})).await
}

async fn preview_command(command: &str, args: serde_json::Value) -> Result<SourceFrame, String> {
    let bytes = js_sys::Uint8Array::new(
        &invoke(command, arguments(&args)?)
            .await
            .map_err(error_text)?,
    );
    if bytes.length() as usize > crate::transport::PACKET_LIMIT {
        return Err("Preview exceeds binary transport limit".into());
    }
    let bytes = bytes.to_vec();
    let packet = crate::transport::parse_preview_packet(&bytes)?;
    let url = image_url(js_sys::Uint8Array::from(packet.bytes), packet.mime)?;
    Ok(SourceFrame {
        url,
        time_ms: packet.time_ms,
        duration_ms: packet.duration_ms,
    })
}

pub async fn cue_evidence(cue_id: u64) -> Result<String, String> {
    let args = arguments(&serde_json::json!({"cueId":cue_id}))?;
    let value = invoke("cue_evidence", args).await.map_err(error_text)?;
    image_url(js_sys::Uint8Array::new(&value), "image/png")
}

fn image_url(bytes: js_sys::Uint8Array, mime: &str) -> Result<String, String> {
    if bytes.length() > 8 * 1024 * 1024 {
        return Err("Preview exceeds binary transport limit".into());
    }
    let parts = js_sys::Array::new();
    parts.push(&bytes.buffer());
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(mime);
    let blob = web_sys::Blob::new_with_buffer_source_sequence_and_options(&parts, &options)
        .map_err(error_text)?;
    web_sys::Url::create_object_url_with_blob(&blob).map_err(error_text)
}

fn error_text(value: JsValue) -> String {
    value
        .as_string()
        .or_else(|| {
            js_sys::JSON::stringify(&value)
                .ok()
                .and_then(|v| v.as_string())
        })
        .unwrap_or_else(|| {
            "Native bridge unavailable. Launch the packaged desktop application".into()
        })
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Source {
    pub token: String,
    pub name: String,
    pub fingerprint: String,
    pub media: MediaInfo,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Destination {
    pub token: String,
    pub name: String,
}
#[derive(Clone, Debug, Default, Deserialize)]
pub struct JobStatus {
    pub id: String,
    pub state: String,
    pub progress: Option<Progress>,
    pub error: Option<String>,
    pub project_ready: bool,
}
#[derive(Clone, Debug, Deserialize)]
pub struct QueueEntry {
    pub id: String,
    pub name: String,
    pub output_name: String,
    pub language: String,
    pub device: String,
    pub quality: String,
    pub state: String,
    pub needs_regrant: bool,
    pub resumable: bool,
    pub error: Option<String>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Started {
    pub id: String,
    pub source: Source,
    pub output: Destination,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Model {
    pub id: String,
    pub languages: Vec<String>,
    pub installed: bool,
    pub verified: bool,
    pub message: String,
}
#[derive(Clone, Debug, Deserialize)]
pub struct HistoryEntry {
    pub token: String,
    pub name: String,
    pub modified: Option<u64>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Dependency {
    pub component: String,
    pub state: String,
    pub message: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DropOutcome {
    pub kind: String,
    pub source: Option<Source>,
    pub queued: Vec<QueueEntry>,
    pub added_count: usize,
    pub skipped_unsupported: usize,
    pub truncated: bool,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Doctor {
    pub data_root: String,
    pub models_root: String,
    pub runtimes_present: bool,
    pub dependencies: Vec<Dependency>,
    pub log_available: bool,
    pub platform: String,
    pub models: Vec<Model>,
    pub message: String,
}
