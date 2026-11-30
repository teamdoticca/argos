//! Node-API bindings for Argos. Snapshot remains sole business truth.
//!
//! Every export runs inside [`guard`], so a Rust panic becomes a JS error instead of
//! aborting the process. Blocking work also has `*Async` variants that run on the libuv
//! thread pool and return promises.

use argos_backend::{WatchBackend, WatchSession};
use argos_core::{
    affected_scopes, compute_delta as compute_delta_core, explain_scope, find_owner, list_nodes,
    list_scopes, snapshot_validate, workspace_health, DomainEvent, OpenOptions,
    Workspace as CoreWorkspace, WorkspaceSnapshot,
};
use napi::bindgen_prelude::*;
use napi_derive::napi;
use parking_lot::Mutex;
use serde::Serialize;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::Arc;

/// Workspace state shared by the JS object and its async tasks.
pub struct Shared {
    workspace: CoreWorkspace,
    watch: Mutex<Option<WatchSession>>,
}

impl Shared {
    fn open(root: &str, options: OpenOptions) -> Result<Self> {
        Ok(Self {
            workspace: CoreWorkspace::open(root, options).map_err(to_napi_err)?,
            watch: Mutex::new(None),
        })
    }

    fn poll(&self) -> Result<serde_json::Value> {
        let mut guard = self.watch.lock();
        let Some(session) = guard.as_mut() else {
            return Err(Error::from_reason("watch not started"));
        };
        let events = session.poll(&self.workspace).map_err(to_napi_err)?;
        drop(guard);
        to_json(&events)
    }
}

#[napi]
pub struct Workspace {
    shared: Arc<Shared>,
}

#[napi]
impl Workspace {
    /// Open a workspace synchronously. `options` is an options object or its JSON text.
    #[napi(factory)]
    pub fn open(root: String, options: Option<serde_json::Value>) -> Result<Self> {
        guard(|| {
            let options = parse_open_options(options)?;
            Ok(Self {
                shared: Arc::new(Shared::open(&root, options)?),
            })
        })
    }

    /// Open a workspace on the libuv thread pool.
    #[napi]
    pub fn open_async(
        root: String,
        options: Option<serde_json::Value>,
    ) -> Result<AsyncTask<OpenTask>> {
        guard(|| {
            let options = parse_open_options(options)?;
            Ok(AsyncTask::new(OpenTask { root, options }))
        })
    }

    #[napi(getter)]
    pub fn current_snapshot(&self) -> Result<serde_json::Value> {
        guard(|| to_json(self.shared.workspace.current_snapshot().as_ref()))
    }

    #[napi]
    pub fn rebuild_snapshot(&self) -> Result<serde_json::Value> {
        guard(|| {
            let snap = self
                .shared
                .workspace
                .rebuild_snapshot()
                .map_err(to_napi_err)?;
            to_json(snap.as_ref())
        })
    }

    /// Rebuild on the libuv thread pool.
    #[napi]
    pub fn rebuild_snapshot_async(&self) -> AsyncTask<RebuildTask> {
        AsyncTask::new(RebuildTask {
            shared: self.shared.clone(),
        })
    }

    #[napi]
    pub fn list_nodes(&self) -> Result<serde_json::Value> {
        guard(|| {
            let snap = self.shared.workspace.current_snapshot();
            let nodes: Vec<_> = list_nodes(&snap).into_iter().cloned().collect();
            to_json(&nodes)
        })
    }

    #[napi]
    pub fn list_scopes(&self) -> Result<serde_json::Value> {
        guard(|| to_json(list_scopes(&self.shared.workspace.current_snapshot())))
    }

    #[napi]
    pub fn find_owner(&self, path: String) -> Result<serde_json::Value> {
        guard(|| {
            let snap = self.shared.workspace.current_snapshot();
            to_json(&find_owner(&snap, Path::new(&path)))
        })
    }

    #[napi]
    pub fn explain_path(&self, path: String) -> Result<serde_json::Value> {
        guard(|| to_json(&self.shared.workspace.explain_path(Path::new(&path))))
    }

    /// Explain one scope by its node ID or root path.
    #[napi]
    pub fn explain_scope(&self, scope: String) -> Result<serde_json::Value> {
        guard(|| {
            to_json(&explain_scope(
                &self.shared.workspace.current_snapshot(),
                &scope,
            ))
        })
    }

    #[napi]
    pub fn health(&self) -> Result<serde_json::Value> {
        guard(|| to_json(&workspace_health(&self.shared.workspace.current_snapshot())))
    }

    #[napi]
    pub fn platform_info(&self) -> Result<serde_json::Value> {
        guard(|| to_json(&self.shared.workspace.platform_info()))
    }

    #[napi]
    pub fn watch_start(&self) -> Result<()> {
        guard(|| {
            let session = WatchSession::start(&self.shared.workspace, create_native_backend())
                .map_err(to_napi_err)?;
            if let Some(mut previous) = self.shared.watch.lock().replace(session) {
                let _ = previous.stop();
            }
            Ok(())
        })
    }

    #[napi]
    pub fn watch_stop(&self) -> Result<()> {
        guard(|| {
            if let Some(mut session) = self.shared.watch.lock().take() {
                session.stop().map_err(to_napi_err)?;
            }
            Ok(())
        })
    }

    #[napi]
    pub fn watch_poll(&self) -> Result<serde_json::Value> {
        guard(|| self.shared.poll())
    }

    /// Poll on the libuv thread pool so the event loop stays free.
    #[napi]
    pub fn watch_poll_async(&self) -> AsyncTask<PollTask> {
        AsyncTask::new(PollTask {
            shared: self.shared.clone(),
        })
    }

    /// Scope node IDs a change event affects (never paths).
    #[napi]
    pub fn get_affected_scopes(&self, event: serde_json::Value) -> Result<Vec<String>> {
        guard(|| {
            let event: DomainEvent = serde_json::from_value(event).map_err(to_napi_err)?;
            Ok(affected_scopes(
                &self.shared.workspace.current_snapshot(),
                &event,
            ))
        })
    }

    #[napi]
    pub fn close(&self) -> Result<()> {
        self.watch_stop()
    }
}

pub struct OpenTask {
    root: String,
    options: OpenOptions,
}

impl Task for OpenTask {
    type Output = Shared;
    type JsValue = Workspace;

    fn compute(&mut self) -> Result<Self::Output> {
        let options = self.options.clone();
        guard(|| Shared::open(&self.root, options))
    }

    fn resolve(&mut self, _env: Env, output: Self::Output) -> Result<Self::JsValue> {
        Ok(Workspace {
            shared: Arc::new(output),
        })
    }
}

/// JSON result of an async task (`serde_json::Value` has no `TypeName`).
pub struct JsonValue(serde_json::Value);

impl TypeName for JsonValue {
    fn type_name() -> &'static str {
        "unknown"
    }

    fn value_type() -> ValueType {
        ValueType::Unknown
    }
}

impl ToNapiValue for JsonValue {
    unsafe fn to_napi_value(env: napi::sys::napi_env, val: Self) -> Result<napi::sys::napi_value> {
        ToNapiValue::to_napi_value(env, val.0)
    }
}

pub struct RebuildTask {
    shared: Arc<Shared>,
}

impl Task for RebuildTask {
    type Output = serde_json::Value;
    type JsValue = JsonValue;

    fn compute(&mut self) -> Result<Self::Output> {
        guard(|| {
            let snap = self
                .shared
                .workspace
                .rebuild_snapshot()
                .map_err(to_napi_err)?;
            to_json(snap.as_ref())
        })
    }

    fn resolve(&mut self, _env: Env, output: Self::Output) -> Result<Self::JsValue> {
        Ok(JsonValue(output))
    }
}

pub struct PollTask {
    shared: Arc<Shared>,
}

impl Task for PollTask {
    type Output = serde_json::Value;
    type JsValue = JsonValue;

    fn compute(&mut self) -> Result<Self::Output> {
        guard(|| self.shared.poll())
    }

    fn resolve(&mut self, _env: Env, output: Self::Output) -> Result<Self::JsValue> {
        Ok(JsonValue(output))
    }
}

#[napi]
pub fn compute_delta(
    old_snapshot: serde_json::Value,
    new_snapshot: serde_json::Value,
) -> Result<serde_json::Value> {
    guard(|| {
        let old: WorkspaceSnapshot = serde_json::from_value(old_snapshot).map_err(to_napi_err)?;
        let new: WorkspaceSnapshot = serde_json::from_value(new_snapshot).map_err(to_napi_err)?;
        to_json(&compute_delta_core(&old, &new).map_err(to_napi_err)?)
    })
}

/// Check a snapshot against the contract invariants.
#[napi]
pub fn validate_snapshot(snapshot: serde_json::Value) -> Result<serde_json::Value> {
    guard(|| {
        let snap: WorkspaceSnapshot = serde_json::from_value(snapshot).map_err(to_napi_err)?;
        to_json(&snapshot_validate(&snap))
    })
}

/// Run an export body, turning a panic into a JS error.
fn guard<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_panic(f).unwrap_or_else(|msg| Err(Error::from_reason(msg)))
}

/// Catch a panic as `"panic: <message>"`. Kept free of napi types so unit tests link
/// without a Node runtime.
fn catch_panic<T>(f: impl FnOnce() -> T) -> std::result::Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|payload| {
        let msg = if let Some(s) = payload.downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = payload.downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic".into()
        };
        format!("panic: {msg}")
    })
}

/// Options arrive as an object, a JSON string, or nothing.
fn parse_open_options(options: Option<serde_json::Value>) -> Result<OpenOptions> {
    OpenOptions::from_json(&options_text(options)).map_err(to_napi_err)
}

fn options_text(options: Option<serde_json::Value>) -> String {
    match options {
        None | Some(serde_json::Value::Null) => String::new(),
        Some(serde_json::Value::String(s)) => s,
        Some(other) => other.to_string(),
    }
}

fn to_json<T: Serialize + ?Sized>(value: &T) -> Result<serde_json::Value> {
    serde_json::to_value(value).map_err(to_napi_err)
}

fn to_napi_err(e: impl ToString) -> Error {
    Error::from_reason(e.to_string())
}

fn create_native_backend() -> Box<dyn WatchBackend> {
    #[cfg(windows)]
    {
        Box::new(argos_backend_windows::WindowsBackend::new())
    }
    #[cfg(target_os = "linux")]
    {
        Box::new(argos_backend_linux::LinuxBackend::new())
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(argos_backend_macos::MacosBackend::new())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        Box::new(UnsupportedBackend)
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
struct UnsupportedBackend;

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
impl WatchBackend for UnsupportedBackend {
    fn name(&self) -> &str {
        "unsupported"
    }
    fn capabilities(&self) -> argos_backend::PlatformCapabilities {
        argos_backend::PlatformCapabilities {
            recursive_watch: false,
            rename_tracking: false,
            overflow_notifications: false,
            native_journaling: false,
            symlink_handling: false,
            max_watch_resources: None,
        }
    }
    fn start(&mut self, _: &CoreWorkspace, _: &[argos_core::WatchScope]) -> argos_core::Result<()> {
        Err(argos_core::ArgosError::UnsupportedPlatform(
            "no watch backend for this OS".into(),
        ))
    }
    fn stop(&mut self) -> argos_core::Result<()> {
        Ok(())
    }
    fn poll(&mut self) -> argos_core::Result<Vec<DomainEvent>> {
        Ok(vec![])
    }
    fn watched_roots(&self) -> Vec<std::path::PathBuf> {
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Only napi-free helpers: the test binary has no Node runtime to link against.

    #[test]
    fn panics_are_caught_with_their_message() {
        assert_eq!(
            catch_panic(|| -> () { panic!("boom") }).unwrap_err(),
            "panic: boom"
        );
        assert_eq!(catch_panic(|| 7).unwrap(), 7);
    }

    #[test]
    fn open_options_accept_object_string_or_nothing() {
        let parse = |v| OpenOptions::from_json(&options_text(v));
        assert_eq!(parse(None).unwrap(), OpenOptions::default());
        assert_eq!(
            parse(Some(serde_json::Value::Null)).unwrap(),
            OpenOptions::default()
        );
        let obj = serde_json::json!({ "mode": "filesystem" });
        assert_eq!(
            parse(Some(obj)).unwrap().mode.as_deref(),
            Some("filesystem")
        );
        let text = serde_json::Value::String(r#"{"mode":"filesystem"}"#.into());
        assert_eq!(
            parse(Some(text)).unwrap().mode.as_deref(),
            Some("filesystem")
        );
        assert!(parse(Some(serde_json::Value::String("{invalid".into()))).is_err());
        assert!(parse(Some(serde_json::json!({ "include": "x" }))).is_err());
    }
}
