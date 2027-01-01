//! The renderer as a WebAssembly module with a five-function C ABI.
//!
//! Strings cross the boundary as UTF-8 JSON. Results come back as a pointer to
//! a little-endian `u32` length followed by that many bytes, which the caller
//! returns with [`gp_free_result`]. No binding generator is involved, so the
//! module has no version coupling with the JavaScript side.

use gp_scene::{Params, SceneSpec};
use gp_sim::{Scene, Source};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    Catalog,
    Open {
        #[serde(default)]
        id: Option<String>,
        /// Contents of a `.gpscene.json` file, instead of a built-in id.
        #[serde(default)]
        file: Option<String>,
        #[serde(default)]
        params: Params,
    },
    Frame {
        scene: usize,
        t: f64,
    },
    Close {
        scene: usize,
    },
    /// One point of a sweep: the readings of a run at `t`.
    Sample {
        #[serde(default)]
        id: Option<String>,
        #[serde(default)]
        file: Option<String>,
        #[serde(default)]
        params: Params,
        t: f64,
    },
    /// The simulator's answer to the challenge of a scene.
    Judge {
        #[serde(default)]
        id: Option<String>,
        #[serde(default)]
        file: Option<String>,
    },
}

fn source<'a>(id: &'a Option<String>, file: &'a Option<String>) -> Result<Source<'a>, String> {
    match (id, file) {
        (_, Some(text)) => Ok(Source::File(text)),
        (Some(id), None) => Ok(Source::Id(id)),
        (None, None) => Err("the request needs an id or a file".into()),
    }
}

#[derive(Serialize)]
struct Opened {
    scene: usize,
    spec: SceneSpec,
    charts: Vec<gp_scene::Chart>,
    checks: Vec<gp_scene::LawCheck>,
}

thread_local! {
    static OPEN: RefCell<Vec<Option<Box<dyn Scene>>>> = const { RefCell::new(Vec::new()) };
}

fn to_json(v: &impl Serialize) -> Result<String, String> {
    serde_json::to_string(v).map_err(|e| e.to_string())
}

fn handle(request: &str) -> Result<String, String> {
    match serde_json::from_str(request).map_err(|e| e.to_string())? {
        Request::Catalog => to_json(&gp_sim::catalog()),
        Request::Open { id, file, params } => {
            let (spec, scene) = source(&id, &file)?.open(&params)?;
            let (charts, checks) = (scene.charts(), scene.checks());
            let slot = OPEN.with_borrow_mut(|open| {
                let slot = open.iter().position(Option::is_none).unwrap_or(open.len());
                if slot == open.len() {
                    open.push(None);
                }
                open[slot] = Some(scene);
                slot
            });
            to_json(&Opened { scene: slot, spec, charts, checks })
        }
        Request::Frame { scene, t } => OPEN.with_borrow(|open| {
            let s = open.get(scene).and_then(Option::as_ref).ok_or("scene is closed")?;
            to_json(&s.frame(if t.is_finite() { t } else { 0.0 }))
        }),
        Request::Sample { id, file, params, t } => {
            to_json(&gp_sim::sample(source(&id, &file)?, &params, if t.is_finite() { t } else { 0.0 })?)
        }
        Request::Judge { id, file } => {
            let source = source(&id, &file)?;
            let spec = source.open(&Params::new())?.0;
            to_json(&gp_sim::judge(source, &spec.challenge.ok_or("this scene has no challenge")?)?)
        }
        Request::Close { scene } => OPEN.with_borrow_mut(|open| {
            if let Some(s) = open.get_mut(scene) {
                *s = None;
            }
            Ok("null".into())
        }),
    }
}

/// Answers a JSON request with `{"ok": …}` or `{"error": "…"}`.
pub fn call(request: &str) -> String {
    match handle(request) {
        Ok(v) => format!("{{\"ok\":{v}}}"),
        Err(e) => format!("{{\"error\":{}}}", serde_json::Value::String(e)),
    }
}

/// Reserves `len` bytes for a request.
#[unsafe(no_mangle)]
pub extern "C" fn gp_alloc(len: usize) -> *mut u8 {
    Box::leak(vec![0u8; len].into_boxed_slice()).as_mut_ptr()
}

/// Consumes a request written into a [`gp_alloc`] buffer and returns a result.
///
/// # Safety
/// `ptr` must come from `gp_alloc(len)` and must not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gp_call(ptr: *mut u8, len: usize) -> *mut u8 {
    // SAFETY: the caller hands back exactly the allocation made by `gp_alloc`.
    let request = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
    let answer = call(&String::from_utf8_lossy(&request));
    let mut out = (answer.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(answer.as_bytes());
    Box::leak(out.into_boxed_slice()).as_mut_ptr()
}

/// Releases a result of [`gp_call`].
///
/// # Safety
/// `ptr` must come from `gp_call` and must not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gp_free_result(ptr: *mut u8) {
    // SAFETY: `gp_call` stores the payload length in the first four bytes.
    unsafe {
        let len = u32::from_le_bytes(ptr.cast::<[u8; 4]>().read()) as usize + 4;
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn through_abi(request: &str) -> serde_json::Value {
        let ptr = gp_alloc(request.len());
        unsafe {
            std::ptr::copy_nonoverlapping(request.as_ptr(), ptr, request.len());
            let out = gp_call(ptr, request.len());
            let len = u32::from_le_bytes(out.cast::<[u8; 4]>().read()) as usize;
            let v = serde_json::from_slice(std::slice::from_raw_parts(out.add(4), len)).unwrap();
            gp_free_result(out);
            v
        }
    }

    #[test]
    fn scenes_open_play_and_close() {
        let n = through_abi(r#"{"op":"catalog"}"#)["ok"].as_array().unwrap().len();
        assert_eq!(n, gp_sim::catalog().len());
        let open = through_abi(r#"{"op":"open","id":"orbit","params":{"e":0.2}}"#);
        let slot = open["ok"]["scene"].as_u64().unwrap();
        let frame = format!(r#"{{"op":"frame","scene":{slot},"t":1.5}}"#);
        assert_eq!(through_abi(&frame)["ok"]["t"], 1.5);
        through_abi(&format!(r#"{{"op":"close","scene":{slot}}}"#));
        assert!(through_abi(&frame)["error"].is_string());
    }

    #[test]
    fn sweeps_and_challenges_answer() {
        let s = through_abi(r#"{"op":"sample","id":"harmonic-oscillator","params":{"m":4,"k":1},"t":0}"#);
        let period = s["ok"]["readouts"].as_array().unwrap().iter().find(|r| r["label"] == "Period").unwrap();
        assert!((period["value"].as_f64().unwrap() - 4.0 * std::f64::consts::PI).abs() < 1e-9);
        assert!(s["ok"]["worst_law"].as_f64().unwrap() <= 1.0);
        assert_eq!(through_abi(r#"{"op":"judge","id":"harmonic-oscillator"}"#)["ok"]["right"], 1);
    }

    #[test]
    fn bad_requests_answer_with_errors() {
        for r in [
            "",
            "{}",
            r#"{"op":"open"}"#,
            r#"{"op":"open","id":"nope"}"#,
            r#"{"op":"open","file":"{"}"#,
            r#"{"op":"frame","scene":99,"t":0}"#,
        ] {
            assert!(through_abi(r)["error"].is_string(), "{r}");
        }
    }
}
