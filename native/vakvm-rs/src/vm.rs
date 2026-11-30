use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::{env, fs};

use thiserror::Error;

use crate::abi::{AbiEnvelope, AbiValue, BytecodeAbi};

/// Shared, live handle onto a module's global namespace (mirrors Python's
/// self-referential `module_env` given to every exported module function).
type ModuleEnv = Rc<RefCell<BTreeMap<String, Value>>>;

/// One shared, mutable variable slot (Python `Cell`).
type CellHandle = Rc<RefCell<Value>>;

/// Closure environment: captured names mapped to shared cells (Python's
/// per-function `closure_env` dict of `Cell` boxes).
type ClosureEnv = Rc<RefCell<BTreeMap<String, CellHandle>>>;

const CALL_BUILTIN_NAMES: &[&str] = &[
    "पाठ_कर",
    "str",
    "परास",
    "range",
    "दीर्घता",
    "len",
    "प्रकार",
    "type",
    "संख्या",
    "int",
    "दशमलव",
    "float",
    "मुद्रय",
    "print",
    "पठन",
    "लेखन",
    "खोलो",
    "अस्तित्व",
    "मिटाओ",
    "सूची_निर्देशिका",
    "बनाओ_निर्देशिका",
    "परिवेश_प्राप्त",
    "परिवेश_सेट",
    "प्रणाली_कमांड",
    "मंच",
    "कार्य_निर्देशिका",
    "संयोग",
    "विभाजन",
    "छाँटो",
    "उच्च",
    "निम्न",
    "पूर्णांक_कर",
    "क्रमबद्ध",
    "योग",
    "अधिकतम",
    "न्यूनतम",
    "कुंजियाँ",
    "मान",
    "वर्गमूल",
    "परम",
    "_math_cos",
    "_math_sin",
    "_math_tan",
    "_math_sqrt",
    "_math_abs",
    "_math_floor",
    "_math_ceil",
    "_math_round",
    "_math_degrees",
    "_math_radians",
    "जाल_लाओ",
    "जाल_भेजो",
    "जाल_डाउनलोड",
    "जाल_पुट",
    "जाल_हटाओ",
    "समय",
    "निद्रा",
    "धागा_शुरू",
    "सेट_टाइमआउट",
    "सेट_इंटरवल",
    "क्लियर_टाइमआउट",
    "async_sleep",
    "रेगेक्स_खोज",
    "रेगेक्स_बदलो",
    "जेसन_लिखो",
    "जेसन_पढ़ो",
    "परिभाषय",
    "दावा",
    "नियम",
    "मूल्यांकन",
    "सिद्ध_है",
    "प्रमाण_लॉग",
    "प्रमाण_रीसेट",
    "आत्म_मूल्य",
    "भाव_पढ़ो",
    "अवस्था_पढ़ो",
    "सभी_भाव",
    "सभी_अवस्था",
    "आत्म_इतिहास",
    "आत्म_है",
    "आत्म_भाव",
    "आत्म_अवस्था",
    "आत्म_मूल",
    "_chitra_canvas",
    "_chitra_fill",
    "_chitra_point",
    "_chitra_line",
    "_chitra_circle",
    "_chitra_rect",
    "_chitra_polygon",
    "_chitra_text",
    "_chitra_save",
    "_chitra_load",
    "_chitra_color",
    "_chitra_colors",
    "_chitra_width",
    "_chitra_height",
    "_chitra_pixel_get",
    "_chitra_pixel_set",
    "_chitra_clear",
    "_chitra_text_centered",
    "_chitra_gradient",
    "_chitra_rotate",
    "_chitra_mandala",
    "_chitra_kaleidoscope",
    "पायथन_आयात",
    "पायथन_चलाओ",
    "पायथन_मूल्यांकन",
    "अक्षर_मान",
];

const BUILTIN_NAMES: &[&str] = &[
    "पाठ_कर",
    "str",
    "परास",
    "range",
    "दीर्घता",
    "len",
    "प्रकार",
    "type",
    "संख्या",
    "int",
    "दशमलव",
    "float",
    "मुद्रय",
    "print",
    "पठन",
    "लेखन",
    "खोलो",
    "अस्तित्व",
    "मिटाओ",
    "सूची_निर्देशिका",
    "बनाओ_निर्देशिका",
    "परिवेश_प्राप्त",
    "परिवेश_सेट",
    "प्रणाली_कमांड",
    "मंच",
    "कार्य_निर्देशिका",
    "संयोग",
    "विभाजन",
    "छाँटो",
    "उच्च",
    "निम्न",
    "पूर्णांक_कर",
    "क्रमबद्ध",
    "योग",
    "अधिकतम",
    "न्यूनतम",
    "कुंजियाँ",
    "मान",
    "वर्गमूल",
    "परम",
    "_math_cos",
    "_math_sin",
    "_math_tan",
    "_math_sqrt",
    "_math_abs",
    "_math_floor",
    "_math_ceil",
    "_math_round",
    "_math_degrees",
    "_math_radians",
    "जाल_लाओ",
    "जाल_भेजो",
    "जाल_डाउनलोड",
    "जाल_पुट",
    "जाल_हटाओ",
    "समय",
    "निद्रा",
    "धागा_शुरू",
    "सेट_टाइमआउट",
    "सेट_इंटरवल",
    "क्लियर_टाइमआउट",
    "async_sleep",
    "रेगेक्स_खोज",
    "रेगेक्स_बदलो",
    "जेसन_लिखो",
    "जेसन_पढ़ो",
    "परिभाषय",
    "दावा",
    "नियम",
    "मूल्यांकन",
    "सिद्ध_है",
    "प्रमाण_लॉग",
    "प्रमाण_रीसेट",
    "आत्म_मूल्य",
    "भाव_पढ़ो",
    "अवस्था_पढ़ो",
    "सभी_भाव",
    "सभी_अवस्था",
    "आत्म_इतिहास",
    "आत्म_है",
    "आत्म_भाव",
    "आत्म_अवस्था",
    "आत्म_मूल",
    "_chitra_canvas",
    "_chitra_fill",
    "_chitra_point",
    "_chitra_line",
    "_chitra_circle",
    "_chitra_rect",
    "_chitra_polygon",
    "_chitra_text",
    "_chitra_save",
    "_chitra_load",
    "_chitra_color",
    "_chitra_colors",
    "_chitra_width",
    "_chitra_height",
    "_chitra_pixel_get",
    "_chitra_pixel_set",
    "_chitra_clear",
    "_chitra_text_centered",
    "_chitra_gradient",
    "_chitra_rotate",
    "_chitra_mandala",
    "_chitra_kaleidoscope",
    "पायथन_आयात",
    "पायथन_चलाओ",
    "पायथन_मूल्यांकन",
    "अक्षर_मान",
    "bool",
    "list",
    "dict",
    "set",
    "callable",
    "hasattr",
    "isinstance",
    "all",
    "any",
    "__match_exception__",
];

#[derive(Debug, Clone)]
pub struct SliceValue {
    start: Option<i64>,
    stop: Option<i64>,
    step: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct IterState {
    items: Vec<Value>,
    index: usize,
}

/// Saved execution state of a Vak coroutine (Python `VakCoroutine`).
///
/// The compiler only emits `AWAIT` inside `अतुल्यकालिक कर्म` bodies, so a
/// suspension point always lives in the coroutine's own top frame — exactly
/// the state saved here (Python's `_resume_coroutine` likewise restarts from
/// `frames = [coroutine.frame]`, losing nothing because nested sync calls
/// cannot await).
pub type CoroutineRef = Rc<RefCell<VmCoroutine>>;

#[derive(Debug, Clone)]
pub struct VmCoroutine {
    pub name: String,
    bytecode: Rc<BytecodeAbi>,
    root: Rc<BytecodeAbi>,
    module_env: Option<ModuleEnv>,
    env: Option<ClosureEnv>,
    locals: Vec<Value>,
    frame_cells: BTreeMap<usize, CellHandle>,
    stack: Vec<Value>,
    pc: usize,
    handlers: Vec<usize>,
    /// Python `VakCoroutine.completed`: set when execution finished, whether
    /// with a value or with an escaped exception.
    completed: bool,
    /// Python `VakCoroutine.result`: the return value, or the message of the
    /// exception that escaped the coroutine body (`_run_task` stores the
    /// exception object as `coro.result`; the native VM keeps its Display
    /// string, which is all the trap/waiter propagation surfaces).
    result: Option<Result<Value, String>>,
    suspended: bool,
    /// Nested coroutine this one is waiting on (Python `waiting_on`).
    waiting_on: Option<CoroutineRef>,
}

impl VmCoroutine {
    /// Python `VakCoroutine.__repr__` → `"VakCoroutine({name}, {status})"`.
    fn status_repr(&self) -> String {
        let status = if self.suspended {
            "suspended"
        } else if self.completed {
            "completed"
        } else {
            "active"
        };
        format!("VakCoroutine({}, {})", self.name, status)
    }
}

/// Python `SleepRequest` — the awaitable returned by `async_sleep`.
pub type SleepRef = Rc<RefCell<SleepRequestState>>;

#[derive(Debug, Clone)]
pub struct SleepRequestState {
    seconds: f64,
    /// Unix timestamp (seconds) the sleep wakes at; mirrors the Python
    /// dataclass field used by `_schedule_sleep` and `SleepRequest.__repr__`.
    wake_time: f64,
    ready: bool,
}

impl SleepRequestState {
    /// Python `SleepRequest.__repr__` → `"SleepRequest(ready)"` or
    /// `"SleepRequest(wake_at={wake_time:.6f})"`.
    fn repr(&self) -> String {
        if self.ready {
            "SleepRequest(ready)".to_string()
        } else {
            format!("SleepRequest(wake_at={:.6})", self.wake_time)
        }
    }
}

/// Python `Timer` — created by `सेट_टाइमआउट` / `सेट_इंटरवल`.
pub type TimerRef = Rc<RefCell<TimerEntry>>;

#[derive(Debug, Clone)]
pub struct TimerEntry {
    delay: f64,
    /// Unix timestamp (seconds) of the next fire.
    next_fire: f64,
    callback: Value,
    repeat: bool,
    cancelled: bool,
}

impl TimerEntry {
    /// Python `Timer.__repr__` → `"Timer(fires_in_{delay}s)"`,
    /// `"Timer(fires_in_{delay}s (repeating))"` or `"Timer(cancelled)"`.
    fn repr(&self) -> String {
        if self.cancelled {
            return "Timer(cancelled)".to_string();
        }
        let repeat = if self.repeat { " (repeating)" } else { "" };
        format!("Timer(fires_in_{}s{})", float_repr(self.delay), repeat)
    }
}

fn float_repr(value: f64) -> String {
    let text = value.to_string();
    if text.contains('.') || text.contains('e') || text.contains('E') {
        text
    } else {
        format!("{text}.0")
    }
}

fn unix_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs_f64())
        .unwrap_or(0.0)
}

/// One scheduled event-loop task (Python `Task`): a coroutine plus its
/// scheduling bookkeeping. Tasks are identified by the coroutine itself, so
/// a Vec of these mirrors `EventLoop.tasks`.
#[derive(Debug, Clone)]
struct EventLoopTask {
    /// Mirrors Python `Task.__name` (repr parity in `event_loop.py`); the
    /// Rust VM identifies tasks by the coroutine itself, so the name is
    /// carried but not read.
    #[allow(dead_code)]
    name: String,
    coro: CoroutineRef,
}

/// Per-VM event loop state mirroring `runtime/src/event_loop.py::EventLoop`
/// (Python keeps a process-wide singleton; a native VM run is one process
/// execution, so per-VM is the same observable behavior).
#[derive(Debug, Default)]
struct EventLoopState {
    tasks: Vec<EventLoopTask>,
    /// `(wake_time, task_coroutine, request)` — Python `_sleeping_tasks`.
    sleeping: Vec<(f64, CoroutineRef, SleepRef)>,
    /// Registered timers (Python `EventLoop.timers`).
    timers: Vec<TimerRef>,
    task_counter: usize,
}

/// A Vak "thread" spawned by `धागा_शुरू`.
///
/// Python runs each thread on a real OS thread with a fresh VM that shares
/// `globals`/`builtins`/`module_cache`; the GIL serializes bytecode
/// execution, so threads make progress between/inside blocking calls. The
/// native VM mirrors that observable model with cooperative green threads on
/// the shared VM (same globals — sharing is exact), because the `Value`
/// graph is `Rc`-based and cannot move across OS threads. A thread body is
/// executed as a resumable coroutine: it runs at spawn (Python `t.start()`
/// begins immediately), parks at a top-level `निद्रा` onto the virtual clock
/// shared with the main program's sleeps, and is joined at program end like
/// Python's non-daemon threads.
#[derive(Debug, Clone)]
struct GreenThread {
    coro: CoroutineRef,
    /// Absolute wake time on the green-thread clock while parked at
    /// `निद्रा`; `None` while runnable, blocked on an await, or finished.
    parked: Option<f64>,
    finished: bool,
}

/// Suspended-frame state handed back into `execute_bytecode` when a
/// coroutine resumes (Python `_resume_coroutine` restoring the frame).
struct ResumeState {
    stack: Vec<Value>,
    pc: usize,
    handlers: Vec<usize>,
}

/// Persistent Python session behind the native VM's `पायथन_*` bridge
/// (`native/vakvm-rs/pybridge_driver.py` over JSON lines). The Python VM's
/// bridge lives in-process; the native VM needs Python for the same calls,
/// so it drives a child interpreter — same contract, one process boundary.
#[derive(Debug)]
pub(crate) struct PySession {
    child: Option<std::process::Child>,
    stdin: Option<std::process::ChildStdin>,
    /// BufReader over the child's stdout: one JSON response per request line.
    stdout: Option<std::io::BufReader<std::process::ChildStdout>>,
}

impl PySession {
    fn spawn() -> Result<Rc<RefCell<Self>>, VmError> {
        let project_root = find_project_root().ok_or(VmError::ProjectRootNotFound)?;
        let driver = project_root
            .join("native")
            .join("vakvm-rs")
            .join("pybridge_driver.py");
        if !driver.exists() {
            return Err(VmError::ImportBridgeFailed(format!(
                "pybridge driver missing: {}",
                driver.display()
            )));
        }
        let mut errors: Vec<String> = Vec::new();
        for (program, prefix_args) in python_command_candidates() {
            let mut command = Command::new(&program);
            for arg in &prefix_args {
                command.arg(arg);
            }
            command.arg(&driver);
            command.current_dir(&project_root);
            command.stdin(std::process::Stdio::piped());
            command.stdout(std::process::Stdio::piped());
            command.stderr(std::process::Stdio::null());
            match command.spawn() {
                Ok(mut child) => {
                    let stdin = child.stdin.take();
                    let stdout = child.stdout.take().map(std::io::BufReader::new);
                    return Ok(Rc::new(RefCell::new(Self {
                        child: Some(child),
                        stdin,
                        stdout,
                    })));
                }
                Err(error) => errors.push(format!("{program}: {error}")),
            }
        }
        Err(VmError::PythonNotFound)
    }

    /// Send one request line and read its response. The driver answers
    /// strictly one line per request, so a blocking `read_line` is the
    /// synchronous equivalent of the Python VM's in-process call.
    fn request(&mut self, payload: serde_json::Value) -> Result<serde_json::Value, String> {
        use std::io::{BufRead, Write};
        // The protocol is strictly synchronous — one request line, then one
        // response line — so no request counter is needed. Note `id` on the
        // wire is the OBJECT id the op targets (getattr/call/str), never a
        // sequence number.
        let body = payload;
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| "python session closed".to_string())?;
        writeln!(stdin, "{body}").map_err(|error| error.to_string())?;
        stdin.flush().map_err(|error| error.to_string())?;
        let stdout = self
            .stdout
            .as_mut()
            .ok_or_else(|| "python session closed".to_string())?;
        let mut line = String::new();
        let read = stdout.read_line(&mut line).map_err(|error| error.to_string())?;
        if read == 0 {
            return Err("python session ended unexpectedly".to_string());
        }
        serde_json::from_str(&line).map_err(|error| error.to_string())
    }
}

impl Drop for PySession {
    fn drop(&mut self) {
        if let Some(child) = self.child.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Which `py_bridge` wrapper semantics a `PyObjectHandle` carries. The
/// reference VM wraps values at different sites with different classes, and
/// each class has its own call/error/repr behavior:
/// - `PythonObjectWrapper` (modules, opaque objects): call errors are
///   `"Error calling {module}: …"`, repr is `PythonObject({module}.{type})`.
/// - `WrappedCallable` (functions/methods): call errors are
///   `"Error in {module}.{name}: …"`, repr is `PythonFunction({module}.{name})`.
/// - `PythonClassWrapper` (types from convert_to_vak): calling instantiates,
///   errors are `"Error creating {cls}: …"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PyWrapperKind {
    Object,
    Callable,
    Class,
}

/// Opaque handle onto a live Python object in the bridge session (Python
/// VM: `PythonObjectWrapper` / `WrappedCallable` / `PythonClassWrapper`).
#[derive(Debug, Clone)]
pub struct PyObjectHandle {
    pub id: u64,
    /// Shared bridge session — `pub(crate)` because `PySession` internals
    /// are an implementation detail of this module, not of the crate's
    /// public API.
    pub(crate) session: Rc<RefCell<PySession>>,
    /// py_bridge wrapper module name — every error string carries it.
    pub module_name: String,
    /// `type(obj).__name__` as reported by the driver.
    pub type_name: String,
    /// Which wrapper semantics this handle has (see `PyWrapperKind`).
    pub kind: PyWrapperKind,
    /// `func.__name__` for callables (`WrappedCallable.__name__`, used in
    /// `"Error in {module}.{name}: …"` messages).
    pub func_name: Option<String>,
}

impl PyObjectHandle {
    /// Send one bridge request and return the raw response object — error
    /// interpretation is per-call-site because the reference VM swallows raw
    /// AttributeErrors at its ATTR_GET opcode (`get_attr`) while every other
    /// py_bridge exception surfaces with its own message (`call`).
    fn send(&self, payload: serde_json::Value) -> Result<serde_json::Value, VmError> {
        let response = self
            .session
            .borrow_mut()
            .request(payload)
            .map_err(|error| {
                VmError::ImportBridgeFailed(format!("python bridge session failed: {error}"))
            })?;
        if response.get("ok").and_then(serde_json::Value::as_bool) == Some(true) {
            return Ok(response);
        }
        let error = response
            .get("error")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unknown python bridge error")
            .to_string();
        let is_attribute_error = response
            .get("error_kind")
            .and_then(serde_json::Value::as_str)
            == Some("attribute_error");
        Err(if is_attribute_error {
            // The driver's raw-AttributeError marker. The reference VM's
            // ATTR_GET opcode converts any such error into its own
            // "Object has no attribute …" message, discarding the wrapper's
            // text — get_attr rebuilds that message from the attr name.
            VmError::PyObjectAttributeError(error)
        } else {
            VmError::PythonBridge(error)
        })
    }

    fn response_value(
        &self,
        response: serde_json::Value,
        what: &str,
    ) -> Result<serde_json::Value, VmError> {
        response
            .get("value")
            .cloned()
            .ok_or_else(|| VmError::ImportBridgeFailed(format!("{what} response missing value")))
    }

    /// py_bridge `PythonObjectWrapper.__getattr__`:
    /// - private names raise a raw AttributeError (which the reference VM's
    ///   ATTR_GET opcode swallows into "Object has no attribute '<name>'");
    /// - missing names raise PythonBridgeError("Attribute '<name>' not found
    ///   in <module>") — the module name inherited by the wrapper;
    /// - `WrappedCallable.__getattr__` has no module in its message
    ///   ("Attribute '<name>' not found") and treats its own internals
    ///   (`_func`, `_module_name`, `__name__`, `__class__`) as private.
    pub fn get_attr(&self, attr_name: &str) -> Result<Value, VmError> {
        let private = match self.kind {
            PyWrapperKind::Object => attr_name.starts_with('_'),
            // WrappedCallable.__getattr__ blocks exactly these four names
            // with a raw AttributeError; every other name goes to the
            // wrapped function's getattr (bridge-level errors).
            PyWrapperKind::Callable => {
                matches!(attr_name, "_func" | "_module_name" | "__name__" | "__class__")
            }
            // PythonClassWrapper has no __getattr__ override and no public
            // members: every attribute access raises a raw AttributeError →
            // swallowed by the VM. (The wrapper's own `_cls`/`_module_name`
            // internals would be reachable in Python — documented divergence.)
            PyWrapperKind::Class => true,
        };
        if private {
            return Err(VmError::PyObjectAttributeError(format!(
                "Object has no attribute '{attr_name}'"
            )));
        }
        let response = self.send(serde_json::json!({
            "op": "getattr",
            "id": self.id,
            "name": attr_name,
            "module": self.module_name,
            "kind": match self.kind {
                PyWrapperKind::Object => "object",
                PyWrapperKind::Callable => "callable",
                PyWrapperKind::Class => "class",
            },
        }))?;
        let encoded = self.response_value(response, "getattr")?;
        decode_py_value(&encoded, &self.session, &self.module_name)
    }

    /// py_bridge call semantics. `convert_to_python` unwraps bridge handles
    /// back to their raw Python objects before the call.
    pub fn call(
        &self,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
    ) -> Result<Value, VmError> {
        let encoded_args = args
            .iter()
            .map(encode_py_arg)
            .collect::<Result<Vec<_>, VmError>>()?;
        let encoded_kwargs = kwargs
            .iter()
            .map(|(key, value)| encode_py_arg(value).map(|encoded| (key.clone(), encoded)))
            .collect::<Result<Vec<(String, _)>, VmError>>()?;
        let response = self.send(serde_json::json!({
            "op": "call",
            "id": self.id,
            "module": self.module_name,
            "name": self.func_name.clone().unwrap_or_else(|| "unknown".into()),
            "kind": match self.kind {
                PyWrapperKind::Object => "object",
                PyWrapperKind::Callable => "callable",
                PyWrapperKind::Class => "class",
            },
            "args": encoded_args,
            "kwargs": encoded_kwargs,
        }))?;
        let encoded = self.response_value(response, "call")?;
        // convert_to_vak at the call boundary: wrappers created from a plain
        // call result are named "python"; instances created by calling a
        // class wrapper keep that class wrapper's module name
        // (PythonClassWrapper.__call__ → PythonObjectWrapper(instance, self.module_name)).
        let wrapper_module = match self.kind {
            PyWrapperKind::Class => self.module_name.clone(),
            _ => "python".to_string(),
        };
        decode_py_value(&encoded, &self.session, &wrapper_module)
    }

    /// Python `str(wrapper)`: `PythonObjectWrapper.__str__` is
    /// `str(self._obj)` (a real round-trip); `WrappedCallable` and
    /// `PythonClassWrapper` have no `__str__`, so Python would show the
    /// default object repr with a memory address — inherently
    /// non-deterministic, so the native VM renders the deterministic
    /// py_bridge repr form instead (documented divergence).
    pub fn py_str(&self) -> Result<String, String> {
        if self.kind == PyWrapperKind::Object {
            let response = self
                .send(serde_json::json!({ "op": "str", "id": self.id }))
                .map_err(|error| error.to_string())?;
            return response
                .get("value")
                .and_then(|value| value.get("v"))
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| "python bridge str response missing value".to_string());
        }
        Ok(self.py_repr())
    }

    /// Python `repr(wrapper)`:
    /// - `PythonObjectWrapper.__repr__` → `PythonObject({module}.{type})`;
    /// - `WrappedCallable.__repr__` → `PythonFunction({module}.{name})`;
    /// - `PythonClassWrapper` has no `__repr__` (Python shows a memory
    ///   address) → the native VM renders a stable descriptive form.
    pub fn py_repr(&self) -> String {
        match self.kind {
            PyWrapperKind::Object => {
                format!("PythonObject({}.{})", self.module_name, self.type_name)
            }
            PyWrapperKind::Callable => format!(
                "PythonFunction({}.{})",
                self.module_name,
                self.func_name.as_deref().unwrap_or("unknown")
            ),
            PyWrapperKind::Class => {
                format!("<PythonClassWrapper {}.{}>", self.module_name, self.type_name)
            }
        }
    }
}

/// Encode a native value for the bridge driver (mirror of
/// `py_bridge.convert_to_python`). Values with no Python-side
/// representation become an `"unsupported"` marker, which the driver
/// decodes to an empty tuple — the same thing the reference VM does when a
/// Vak function value (a Python tuple there) is passed straight through to
/// Python code.
fn encode_py_arg(value: &Value) -> Result<serde_json::Value, VmError> {
    match value {
        Value::Null => Ok(serde_json::json!({ "t": "none" })),
        Value::Bool(flag) => Ok(serde_json::json!({ "t": "bool", "v": flag })),
        Value::Int(raw) => Ok(serde_json::json!({ "t": "int", "v": raw })),
        Value::Float(raw) => {
            // JSON cannot carry NaN/Infinity; ship them as tagged strings so
            // the driver can reconstruct the exact f64s.
            if raw.is_finite() {
                Ok(serde_json::json!({ "t": "float", "v": raw }))
            } else {
                Ok(serde_json::json!({ "t": "float_str", "v": format!("{raw}") }))
            }
        }
        Value::Str(text) => Ok(serde_json::json!({ "t": "str", "v": text })),
        Value::List(items) => {
            let encoded = items
                .borrow()
                .iter()
                .map(encode_py_arg)
                .collect::<Result<Vec<_>, VmError>>()?;
            Ok(serde_json::json!({ "t": "list", "v": encoded }))
        }
        // The reference VM passes Vak tuples through as Python tuples.
        Value::Tuple(items) => {
            let encoded = items
                .iter()
                .map(encode_py_arg)
                .collect::<Result<Vec<_>, VmError>>()?;
            Ok(serde_json::json!({ "t": "tuple", "v": encoded }))
        }
        Value::Dict(items) => {
            let encoded = items
                .borrow()
                .iter()
                .map(|(key, value)| {
                    encode_py_arg(key).and_then(|k| encode_py_arg(value).map(|v| vec![k, v]))
                })
                .collect::<Result<Vec<_>, VmError>>()?;
            Ok(serde_json::json!({ "t": "dict", "v": encoded }))
        }
        Value::PyObject(handle) => Ok(serde_json::json!({ "t": "obj", "id": handle.id })),
        other => Ok(serde_json::json!({
            "t": "unsupported",
            "kind": other.type_name(),
        })),
    }
}

/// Decode a driver-encoded value into a native one (mirror of
/// `py_bridge.convert_to_vak`). `wrapper_module` is the module name new
/// object handles carry (see `PyObjectHandle::call` for the rules).
fn decode_py_value(
    encoded: &serde_json::Value,
    session: &Rc<RefCell<PySession>>,
    wrapper_module: &str,
) -> Result<Value, VmError> {
    let kind = encoded
        .get("t")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| VmError::ImportBridgeFailed("bridge value missing kind tag".into()))?;
    match kind {
        "none" => Ok(Value::Null),
        "bool" => Ok(Value::Bool(
            encoded
                .get("v")
                .and_then(serde_json::Value::as_bool)
                .ok_or_else(|| VmError::ImportBridgeFailed("bad bool payload".into()))?,
        )),
        "int" => {
            let number = encoded
                .get("v")
                .and_then(serde_json::Value::as_i64)
                .ok_or_else(|| {
                    VmError::PythonBridge(
                        "Python int too large for the native VM's 64-bit integers".into(),
                    )
                })?;
            Ok(Value::Int(number))
        }
        "float" => Ok(Value::Float(
            encoded
                .get("v")
                .and_then(serde_json::Value::as_f64)
                .ok_or_else(|| VmError::ImportBridgeFailed("bad float payload".into()))?,
        )),
        "float_str" => {
            let text = encoded
                .get("v")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| VmError::ImportBridgeFailed("bad float_str payload".into()))?;
            let parsed: f64 = text
                .parse()
                .map_err(|_| VmError::ImportBridgeFailed(format!("bad float_str value {text}")))?;
            Ok(Value::Float(parsed))
        }
        "str" => Ok(Value::Str(
            encoded
                .get("v")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| VmError::ImportBridgeFailed("bad str payload".into()))?
                .to_string(),
        )),
        "list" => {
            let mut items = Vec::new();
            for entry in encoded
                .get("v")
                .and_then(serde_json::Value::as_array)
                .ok_or_else(|| VmError::ImportBridgeFailed("bad list payload".into()))?
            {
                items.push(decode_py_value(entry, session, wrapper_module)?);
            }
            Ok(Value::List(Rc::new(RefCell::new(items))))
        }
        "tuple" => {
            let mut items = Vec::new();
            for entry in encoded
                .get("v")
                .and_then(serde_json::Value::as_array)
                .ok_or_else(|| VmError::ImportBridgeFailed("bad tuple payload".into()))?
            {
                items.push(decode_py_value(entry, session, wrapper_module)?);
            }
            Ok(Value::Tuple(items))
        }
        "dict" => {
            let mut items = Vec::new();
            for pair in encoded
                .get("v")
                .and_then(serde_json::Value::as_array)
                .ok_or_else(|| VmError::ImportBridgeFailed("bad dict payload".into()))?
            {
                let key_value = pair
                    .as_array()
                    .filter(|pair| pair.len() == 2)
                    .ok_or_else(|| VmError::ImportBridgeFailed("bad dict pair payload".into()))?;
                let key = decode_py_value(&key_value[0], session, wrapper_module)?;
                let value = decode_py_value(&key_value[1], session, wrapper_module)?;
                items.push((key, value));
            }
            Ok(Value::Dict(Rc::new(RefCell::new(items))))
        }
        "obj" => {
            let id = encoded
                .get("id")
                .and_then(serde_json::Value::as_u64)
                .ok_or_else(|| VmError::ImportBridgeFailed("bad obj payload".into()))?;
            let type_name = encoded
                .get("type")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("object")
                .to_string();
            let is_type = encoded
                .get("is_type")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            let callable = encoded
                .get("callable")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            let func_name = encoded
                .get("name")
                .and_then(serde_json::Value::as_str)
                .filter(|_| callable && !is_type)
                .map(str::to_string);
            let kind = if is_type {
                PyWrapperKind::Class
            } else if callable {
                PyWrapperKind::Callable
            } else {
                PyWrapperKind::Object
            };
            Ok(Value::PyObject(PyObjectHandle {
                id,
                session: Rc::clone(session),
                module_name: wrapper_module.to_string(),
                type_name,
                kind,
                func_name,
            }))
        }
        other => Err(VmError::ImportBridgeFailed(format!(
            "unknown bridge value kind {other}"
        ))),
    }
}

/// Consent gate mirroring `py_bridge._require_python_exec_consent` (the
/// gate itself lives on the VM side so the driver never sees gated ops).
fn require_python_exec_consent(feature: &str) -> Result<(), VmError> {
    let granted = env::var("VAK_ALLOW_PYTHON_EXEC")
        .map(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false);
    if granted {
        return Ok(());
    }
    Err(VmError::PythonBridge(format!(
        "{feature} executes arbitrary Python code and is disabled by default for safety. Set VAK_ALLOW_PYTHON_EXEC=1 to enable it. ({feature} स्वैच्छिक Python कोड चलाता है; सहमति देने के लिए VAK_ALLOW_PYTHON_EXEC=1 सेट करें।)"
    )))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Builtin {
    VakStr,
    Range,
    Len,
    VakType,
    ToInt,
    ToFloat,
    Print,
    Join,
    Split,
    Strip,
    Upper,
    Lower,
    Sorted,
    Sum,
    Max,
    Min,
    DictKeys,
    DictValues,
    Sqrt,
    Abs,
    Round,
    Ord,
    Chr,
    Bool,
    List,
    Dict,
    Set,
    Callable,
    HasAttr,
    IsInstance,
    All,
    Any,
    MatchException,
    FileExists,
    MakeDir,
    ReadFile,
    WriteFile,
    RemovePath,
    ListDir,
    // Chitrakala graphics (`branches/chitrakala/runtime.py`):
    ChitraCanvas,
    ChitraFill,
    ChitraPoint,
    ChitraLine,
    ChitraCircle,
    ChitraRect,
    ChitraPolygon,
    ChitraText,
    ChitraSave,
    ChitraLoad,
    ChitraColor,
    ChitraColors,
    ChitraWidth,
    ChitraHeight,
    ChitraPixelGet,
    ChitraPixelSet,
    ChitraClear,
    ChitraTextCentered,
    ChitraGradient,
    ChitraRotate,
    ChitraMandala,
    ChitraKaleidoscope,
    // Extra math helpers (`_math_*` in the Python VM's builtin table):
    MathCos,
    MathSin,
    MathTan,
    MathFloor,
    MathCeil,
    MathDegrees,
    MathRadians,
    // Result tuples (सिद्ध/असिद्ध/फल_*).
    ResultOk,
    ResultErr,
    ResultIsOk,
    ResultIsErr,
    ResultUnwrap,
    ResultError,
    // Time, platform, environment, process.
    Time,
    Sleep,
    Platform,
    GetCwd,
    GetEnv,
    SetEnv,
    SystemCommand,
    // Iteration helpers.
    Enumerate,
    Zip,
    Map,
    Filter,
    // JSON.
    JsonEncode,
    JsonDecode,
    // Pattern matching (प्रत्यभिज्ञा) and term machinery.
    MatchPattern,
    // AtmaLipi (आत्मलिपि).
    AtmaWrap,
    AtmaReadBhav,
    AtmaReadAvastha,
    AtmaAllBhav,
    AtmaAllAvastha,
    AtmaHistory,
    AtmaIs,
    AtmaBhav,
    AtmaAvastha,
    AtmaRoot,
    // गूढार्थ semantic guards.
    DharmaCreate,
    DharmaCheck,
    DharmaValid,
    KarakaSignature,
    KarakaCheck,
    NyayaReport,
    NyayaValid,
    PadarthaClassify,
    // सान्समैटिक proof engine.
    SansmaticDefine,
    SansmaticAssert,
    SansmaticRule,
    SansmaticEvaluate,
    SansmaticIsProvable,
    SansmaticBackwardChain,
    ProofLog,
    ProofSummary,
    ProofSummaryText,
    ProofSnapshot,
    ProofRestore,
    ProofReset,
    TheoremList,
    TheoremDetails,
    TheoremRegister,
    TheoremRegisterRule,
    ProofTrace,
    ProofTraceText,
    ProofTree,
    ProofTreeText,
    ProofExplain,
    ProofExplainText,
    // HTTP client family (Python urllib-backed in the reference VM).
    HttpGet,
    HttpPost,
    HttpPut,
    HttpDelete,
    HttpDownload,
    // Regex family (Python `re` in the reference VM).
    RegexMatch,
    RegexReplace,
    // Async / threading primitives (Python EventLoop + threading in the
    // reference VM).
    ThreadStart,
    SetTimeout,
    SetInterval,
    ClearTimeout,
    AsyncSleep,
    // Python bridge (runtime/stdlib/py_bridge.py in the reference VM).
    PythonImport,
    PythonRun,
    PythonEval,
    Unsupported(String),
}

impl Builtin {
    fn from_name(name: &str) -> Option<Self> {
        let builtin = match name {
            "पाठ_कर" | "str" => Self::VakStr,
            "परास" | "range" => Self::Range,
            "दीर्घता" | "len" => Self::Len,
            "प्रकार" | "type" => Self::VakType,
            "संख्या" | "int" | "पूर्णांक_कर" => Self::ToInt,
            "दशमलव" | "float" => Self::ToFloat,
            "मुद्रय" | "print" => Self::Print,
            "संयोग" => Self::Join,
            "विभाजन" => Self::Split,
            "छाँटो" => Self::Strip,
            "उच्च" => Self::Upper,
            "निम्न" => Self::Lower,
            "क्रमबद्ध" | "sorted" => Self::Sorted,
            "योग" | "sum" => Self::Sum,
            "अधिकतम" | "max" => Self::Max,
            "न्यूनतम" | "min" => Self::Min,
            "कुंजियाँ" => Self::DictKeys,
            "मान" => Self::DictValues,
            "वर्गमूल" | "_math_sqrt" => Self::Sqrt,
            "परम" | "abs" | "_math_abs" => Self::Abs,
            "round" | "_math_round" => Self::Round,
            "अक्षर_मान" | "ord" => Self::Ord,
            "अक्षर_कर" | "chr" => Self::Chr,
            "bool" => Self::Bool,
            "list" => Self::List,
            "dict" => Self::Dict,
            "set" => Self::Set,
            "callable" => Self::Callable,
            "hasattr" => Self::HasAttr,
            "isinstance" => Self::IsInstance,
            "all" => Self::All,
            "any" => Self::Any,
            "__match_exception__" => Self::MatchException,
            "अस्तित्व" => Self::FileExists,
            "बनाओ_निर्देशिका" => Self::MakeDir,
            "पठन" => Self::ReadFile,
            "लेखन" => Self::WriteFile,
            "मिटाओ" => Self::RemovePath,
            "सूची_निर्देशिका" => Self::ListDir,
            "_chitra_canvas" => Self::ChitraCanvas,
            "_chitra_fill" => Self::ChitraFill,
            "_chitra_point" => Self::ChitraPoint,
            "_chitra_line" => Self::ChitraLine,
            "_chitra_circle" => Self::ChitraCircle,
            "_chitra_rect" => Self::ChitraRect,
            "_chitra_polygon" => Self::ChitraPolygon,
            "_chitra_text" => Self::ChitraText,
            "_chitra_save" => Self::ChitraSave,
            "_chitra_load" => Self::ChitraLoad,
            "_chitra_color" => Self::ChitraColor,
            "_chitra_colors" => Self::ChitraColors,
            "_chitra_width" => Self::ChitraWidth,
            "_chitra_height" => Self::ChitraHeight,
            "_chitra_pixel_get" => Self::ChitraPixelGet,
            "_chitra_pixel_set" => Self::ChitraPixelSet,
            "_chitra_clear" => Self::ChitraClear,
            "_chitra_text_centered" => Self::ChitraTextCentered,
            "_chitra_gradient" => Self::ChitraGradient,
            "_chitra_rotate" => Self::ChitraRotate,
            "_chitra_mandala" => Self::ChitraMandala,
            "_chitra_kaleidoscope" => Self::ChitraKaleidoscope,
            "_math_cos" => Self::MathCos,
            "_math_sin" => Self::MathSin,
            "_math_tan" => Self::MathTan,
            "_math_floor" => Self::MathFloor,
            "_math_ceil" => Self::MathCeil,
            "_math_degrees" => Self::MathDegrees,
            "_math_radians" => Self::MathRadians,
            "सिद्ध" => Self::ResultOk,
            "असिद्ध" => Self::ResultErr,
            "फल_सफल_है" => Self::ResultIsOk,
            "फल_विफल_है" => Self::ResultIsErr,
            "फल_खोलो" => Self::ResultUnwrap,
            "फल_त्रुटि" => Self::ResultError,
            "समय" => Self::Time,
            "निद्रा" => Self::Sleep,
            "मंच" => Self::Platform,
            "कार्य_निर्देशिका" => Self::GetCwd,
            "परिवेश_प्राप्त" => Self::GetEnv,
            "परिवेश_सेट" => Self::SetEnv,
            "प्रणाली_कमांड" => Self::SystemCommand,
            "enumerate" => Self::Enumerate,
            "zip" => Self::Zip,
            "map" => Self::Map,
            "filter" => Self::Filter,
            "जेसन_लिखो" => Self::JsonEncode,
            "जेसन_पढ़ो" => Self::JsonDecode,
            "__match_pattern__" => Self::MatchPattern,
            "आत्म_मूल्य" => Self::AtmaWrap,
            "भाव_पढ़ो" => Self::AtmaReadBhav,
            "अवस्था_पढ़ो" => Self::AtmaReadAvastha,
            "सभी_भाव" => Self::AtmaAllBhav,
            "सभी_अवस्था" => Self::AtmaAllAvastha,
            "आत्म_इतिहास" => Self::AtmaHistory,
            "आत्म_है" => Self::AtmaIs,
            "आत्म_भाव" => Self::AtmaBhav,
            "आत्म_अवस्था" => Self::AtmaAvastha,
            "आत्म_मूल" => Self::AtmaRoot,
            "धर्म_निर्माण" => Self::DharmaCreate,
            "धर्म_जाँच" => Self::DharmaCheck,
            "धर्म_मान्य_है" => Self::DharmaValid,
            "कारक_हस्ताक्षर" => Self::KarakaSignature,
            "कारक_जाँच" => Self::KarakaCheck,
            "न्याय_सिद्धि_रिपोर्ट" => Self::NyayaReport,
            "न्याय_सिद्धि_मान्य_है" => Self::NyayaValid,
            "पदार्थ_वर्गीकरण" => Self::PadarthaClassify,
            "परिभाषय" => Self::SansmaticDefine,
            "दावा" => Self::SansmaticAssert,
            "नियम" => Self::SansmaticRule,
            "मूल्यांकन" => Self::SansmaticEvaluate,
            "सिद्ध_है" => Self::SansmaticIsProvable,
            "पश्च_सिद्ध_है" => Self::SansmaticBackwardChain,
            "प्रमाण_लॉग" => Self::ProofLog,
            "प्रमाण_सारांश" => Self::ProofSummary,
            "प्रमाण_सारांश_पाठ" => Self::ProofSummaryText,
            "प्रमाण_स्नैपशॉट" => Self::ProofSnapshot,
            "प्रमाण_पुनर्स्थापय" => Self::ProofRestore,
            "प्रमाण_रीसेट" => Self::ProofReset,
            "प्रमेय_सूची" => Self::TheoremList,
            "प्रमेय_विवरण" => Self::TheoremDetails,
            "प्रमेय_तथ्य" => Self::TheoremRegister,
            "प्रमेय_नियम" => Self::TheoremRegisterRule,
            "प्रमाण_अनुक्रम" => Self::ProofTrace,
            "प्रमाण_अनुक्रम_पाठ" => Self::ProofTraceText,
            "प्रमाण_वृक्ष" => Self::ProofTree,
            "प्रमाण_वृक्ष_पाठ" => Self::ProofTreeText,
            "प्रमाण_व्याख्या" => Self::ProofExplain,
            "प्रमाण_व्याख्या_पाठ" => Self::ProofExplainText,
            "जाल_लाओ" => Self::HttpGet,
            "जाल_भेजो" => Self::HttpPost,
            "जाल_पुट" => Self::HttpPut,
            "जाल_हटाओ" => Self::HttpDelete,
            "जाल_डाउनलोड" => Self::HttpDownload,
            "रेगेक्स_खोज" => Self::RegexMatch,
            "रेगेक्स_बदलो" => Self::RegexReplace,
            // Async / threading primitives — must precede the BUILTIN_NAMES
            // fallback guard below (names listed there without an explicit
            // arm resolve to `Unsupported`).
            "धागा_शुरू" => Self::ThreadStart,
            "सेट_टाइमआउट" => Self::SetTimeout,
            "सेट_इंटरवल" => Self::SetInterval,
            "क्लियर_टाइमआउट" => Self::ClearTimeout,
            "async_sleep" => Self::AsyncSleep,
            "पायथन_आयात" => Self::PythonImport,
            "पायथन_चलाओ" => Self::PythonRun,
            "पायथन_मूल्यांकन" => Self::PythonEval,
            other if BUILTIN_NAMES.contains(&other) => Self::Unsupported(other.to_string()),
            _ => return None,
        };
        Some(builtin)
    }
}

#[derive(Debug, Clone)]
pub struct VakClass {
    name: String,
    methods: BTreeMap<String, BytecodeAbi>,
    root: Option<Rc<BytecodeAbi>>,
    module_env: Option<ModuleEnv>,
}

#[derive(Debug, Clone)]
pub struct VakInstance {
    klass: Rc<VakClass>,
    attrs: BTreeMap<String, Value>,
}

#[derive(Debug, Clone)]
pub struct VakModule {
    name: String,
    attrs: BTreeMap<String, Value>,
    root: Rc<BytecodeAbi>,
}

#[derive(Debug, Clone)]
pub enum Value {
    MissingDefault,
    /// B7: Python VM's `UNSET` sentinel — a slot that was never assigned.
    /// A stored `Null` is a real value and must NOT trigger the
    /// name-fallback chain (Python `_load_named_value` semantics).
    Unset,
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Rc<RefCell<Vec<Value>>>),
    Set(Rc<RefCell<Vec<Value>>>),
    Tuple(Vec<Value>),
    Dict(Rc<RefCell<Vec<(Value, Value)>>>),
    Slice(SliceValue),
    FunctionRef {
        name: String,
        is_async: bool,
        root: Option<Rc<BytecodeAbi>>,
        /// Live handle onto the defining module's globals. Python's import
        /// machinery hands every exported module function the whole module
        /// namespace as its closure environment (`module_env`), so bare
        /// references to sibling module functions resolve through this.
        module_env: Option<ModuleEnv>,
        /// Captured enclosing-scope cells (Python `closure_env`).
        env: Option<ClosureEnv>,
    },
    Class(Rc<VakClass>),
    Instance(Rc<RefCell<VakInstance>>),
    Module(Rc<VakModule>),
    BoundMethod {
        object: Box<Value>,
        method_name: String,
    },
    Builtin(Builtin),
    Iterator(Rc<RefCell<IterState>>),
    /// Chitrakala canvas (`branches/chitrakala` / `runtime/src/bridge/chitrakala`).
    Canvas(crate::chitrakala::CanvasHandle),
    /// Chitrakala color value (returned by `_chitra_color` / `_chitra_pixel_get`).
    Color(crate::chitrakala::ChitraColor),
    /// AtmaLipi consciousness metadata value (आत्मलिपि `AtmaValue`).
    Atma(crate::atmalipi::AtmaHandle),
    /// Vak coroutine (Python `VakCoroutine`), created by calling an
    /// `अतुल्यकालिक कर्म` and driven by the VM event loop.
    Coroutine(CoroutineRef),
    /// Awaitable sleep handle (Python `SleepRequest`, from `async_sleep`).
    SleepRequestV(SleepRef),
    /// Timer handle (Python `Timer`, from `सेट_टाइमआउट` / `सेट_इंटरवल`).
    Timer(TimerRef),
    /// Opaque Python-object handle from the पायथन_* bridge
    /// (`PythonObjectWrapper` / `WrappedCallable` in the reference VM).
    PyObject(PyObjectHandle),
}

impl Value {
    fn from_abi(value: &AbiValue) -> Result<Self, VmError> {
        match value {
            AbiValue::NoDefault => Ok(Self::MissingDefault),
            AbiValue::Null => Ok(Self::Null),
            AbiValue::Bool { value } => Ok(Self::Bool(*value)),
            AbiValue::Int { value } => Ok(Self::Int(*value)),
            AbiValue::Float { value } => Ok(Self::Float(*value)),
            AbiValue::Str { value } => Ok(Self::Str(value.clone())),
            AbiValue::List { items } => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(Self::from_abi(item)?);
                }
                Ok(Self::List(Rc::new(RefCell::new(out))))
            }
            AbiValue::Tuple { items } => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(Self::from_abi(item)?);
                }
                Ok(Self::Tuple(out))
            }
            AbiValue::Dict { items } => {
                let mut out = Vec::with_capacity(items.len());
                for (key, value) in items {
                    out.push((Self::Str(key.clone()), Self::from_abi(value)?));
                }
                Ok(Self::Dict(Rc::new(RefCell::new(out))))
            }
            AbiValue::CallableRef {
                callable_kind,
                name,
                is_async,
            } => {
                if callable_kind != "function" && callable_kind != "coroutine" {
                    return Err(VmError::UnsupportedValue("callable references"));
                }
                Ok(Self::FunctionRef {
                    name: name.clone(),
                    is_async: is_async.unwrap_or(callable_kind == "coroutine"),
                    root: None,
                    module_env: None,
                    env: None,
                })
            }
        }
    }

    fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// B7: true only for the never-assigned slot sentinel.
    fn is_unset(&self) -> bool {
        matches!(self, Self::Unset)
    }

    pub(crate) fn truthy(&self) -> bool {
        match self {
            Self::MissingDefault => true,
            Self::Unset => false,
            Self::Null => false,
            Self::Bool(value) => *value,
            Self::Int(value) => *value != 0,
            Self::Float(value) => *value != 0.0,
            Self::Str(value) => !value.is_empty(),
            Self::List(items) => !items.borrow().is_empty(),
            Self::Set(items) => !items.borrow().is_empty(),
            Self::Tuple(items) => !items.is_empty(),
            Self::Dict(items) => !items.borrow().is_empty(),
            Self::Slice(_) => true,
            Self::FunctionRef { .. }
            | Self::Class(_)
            | Self::Instance(_)
            | Self::Module(_)
            | Self::BoundMethod { .. }
            | Self::Builtin(_)
            | Self::Iterator(_)
            | Self::Canvas(_)
            | Self::Color(_)
            | Self::Atma(_)
            | Self::Coroutine(_)
            | Self::SleepRequestV(_)
            | Self::Timer(_)
            | Self::PyObject(_) => true,
        }
    }

    fn numeric_kind(&self) -> &'static str {
        match self {
            Self::Int(_) => "int",
            Self::Float(_) => "float",
            _ => "non-numeric",
        }
    }

    fn to_f64(&self) -> Result<f64, VmError> {
        match self {
            Self::Int(value) => Ok(*value as f64),
            Self::Float(value) => Ok(*value),
            // Python bools are an int subclass: True + 0.5 == 1.5.
            Self::Bool(value) => Ok(if *value { 1.0 } else { 0.0 }),
            _ => Err(VmError::TypeMismatch {
                expected: "numeric",
                actual: self.numeric_kind(),
            }),
        }
    }

    fn to_i64(&self) -> Result<i64, VmError> {
        match self {
            Self::Int(value) => Ok(*value),
            Self::Float(value) => Ok(value.trunc() as i64),
            Self::Bool(value) => Ok(if *value { 1 } else { 0 }),
            _ => Err(VmError::TypeMismatch {
                expected: "int-compatible",
                actual: self.type_name(),
            }),
        }
    }

    fn add(self, other: Self) -> Result<Self, VmError> {
        // Python bools are int subclasses: normalize to 0/1 ints up front so
        // every mixed bool/int/float pair flows through the standard arms.
        let left = normalize_bool(&self);
        let right = normalize_bool(&other);
        match (left, right) {
            (Self::Int(a), Self::Int(b)) => a
                .checked_add(b)
                .map(Self::Int)
                .ok_or(VmError::UnsupportedValue("integer addition overflow (i64 range)")),
            (Self::Int(a), Self::Float(b)) => Ok(Self::Float(a as f64 + b)),
            (Self::Float(a), Self::Int(b)) => Ok(Self::Float(a + b as f64)),
            (Self::Float(a), Self::Float(b)) => Ok(Self::Float(a + b)),
            (Self::Str(a), Self::Str(b)) => Ok(Self::Str(format!("{a}{b}"))),
            (Self::Str(a), b) => Ok(Self::Str(format!("{a}{}", b.stringify()))),
            (a, Self::Str(b)) => Ok(Self::Str(format!("{}{b}", a.stringify()))),
            (left, right) => Err(VmError::UnsupportedBinary {
                op: "ADD",
                left: left.type_name(),
                right: right.type_name(),
            }),
        }
    }

    fn sub(self, other: Self) -> Result<Self, VmError> {
        let left = normalize_bool(&self);
        let right = normalize_bool(&other);
        match (left, right) {
            (Self::Int(a), Self::Int(b)) => a
                .checked_sub(b)
                .map(Self::Int)
                .ok_or(VmError::UnsupportedValue("integer subtraction overflow (i64 range)")),
            (left, right) => Ok(Self::Float(left.to_f64()? - right.to_f64()?)),
        }
    }

    fn mul(self, other: Self) -> Result<Self, VmError> {
        let left = normalize_bool(&self);
        let right = normalize_bool(&other);
        match (left, right) {
            (Self::Int(a), Self::Int(b)) => a
                .checked_mul(b)
                .map(Self::Int)
                .ok_or(VmError::UnsupportedValue("integer multiplication overflow (i64 range)")),
            // Python semantics: "x" * n repeats n times; n <= 0 yields "".
            (Self::Str(a), Self::Int(b)) => {
                if b <= 0 {
                    Ok(Self::Str(String::new()))
                } else {
                    Ok(Self::Str(a.repeat(b as usize)))
                }
            }
            (Self::Int(a), Self::Str(b)) => {
                if a <= 0 {
                    Ok(Self::Str(String::new()))
                } else {
                    Ok(Self::Str(b.repeat(a as usize)))
                }
            }
            (left, right) => Ok(Self::Float(left.to_f64()? * right.to_f64()?)),
        }
    }

    fn div(self, other: Self) -> Result<Self, VmError> {
        let divisor = other.to_f64()?;
        if divisor == 0.0 {
            return Err(VmError::DivisionByZero);
        }
        Ok(Self::Float(self.to_f64()? / divisor))
    }

    fn idiv(self, other: Self) -> Result<Self, VmError> {
        // Python bools floor-divide as 0/1 ints (True // 1 == 1, an int).
        let left = normalize_bool(&self);
        let right = normalize_bool(&other);
        match (left, right) {
            (Self::Int(a), Self::Int(b)) => {
                if b == 0 {
                    return Err(VmError::IntDivisionByZero);
                }
                // Python "//" is floor division; Rust "/" truncates toward zero.
                let quotient = a / b;
                if (a % b != 0) && ((a < 0) != (b < 0)) {
                    Ok(Self::Int(quotient - 1))
                } else {
                    Ok(Self::Int(quotient))
                }
            }
            (left, right) => {
                let divisor = right.to_f64()?;
                if divisor == 0.0 {
                    return Err(VmError::FloatFloorDivisionByZero);
                }
                // Python float "//" yields a floored float (e.g. -7.0 // 2 == -4.0).
                Ok(Self::Float((left.to_f64()? / divisor).floor()))
            }
        }
    }

    fn modulo(self, other: Self) -> Result<Self, VmError> {
        // Python bools modulo as 0/1 ints (True % 2 == 1, an int).
        let left = normalize_bool(&self);
        let right = normalize_bool(&other);
        match (left, right) {
            (Self::Int(a), Self::Int(b)) => {
                if b == 0 {
                    return Err(VmError::IntDivisionByZero);
                }
                // Python "%" takes the sign of the divisor; Rust "%" truncates.
                let remainder = a % b;
                if remainder != 0 && ((remainder < 0) != (b < 0)) {
                    Ok(Self::Int(remainder + b))
                } else {
                    Ok(Self::Int(remainder))
                }
            }
            (left, right) => {
                let divisor = right.to_f64()?;
                if divisor == 0.0 {
                    return Err(VmError::FloatModuloByZero);
                }
                // Normalize toward the divisor's sign like Python's float "%".
                let dividend = left.to_f64()?;
                let remainder = dividend % divisor;
                if remainder != 0.0 && ((remainder < 0.0) != (divisor < 0.0)) {
                    Ok(Self::Float(remainder + divisor))
                } else {
                    Ok(Self::Float(remainder))
                }
            }
        }
    }

    fn pow(self, other: Self) -> Result<Self, VmError> {
        // Python bools exponentiate as 0/1 ints (True ** 3 == 1, an int).
        let left = normalize_bool(&self);
        let right = normalize_bool(&other);
        match (left, right) {
            (Self::Int(a), Self::Int(b)) if b >= 0 => {
                // Python uses arbitrary-precision ints; saturate at i64 bounds
                // and surface an explicit error instead of panicking.
                a.checked_pow(b as u32)
                    .map(Self::Int)
                    .ok_or(VmError::UnsupportedValue("integer power overflow (i64 range)"))
            }
            (left, right) => Ok(Self::Float(left.to_f64()?.powf(right.to_f64()?))),
        }
    }

    fn neg(self) -> Result<Self, VmError> {
        match self {
            Self::Int(value) => Ok(Self::Int(-value)),
            Self::Float(value) => Ok(Self::Float(-value)),
            // Python -True == -1 (an int).
            Self::Bool(value) => Ok(Self::Int(-(value as i64))),
            other => Err(VmError::UnsupportedUnary {
                op: "NEG",
                actual: other.type_name(),
            }),
        }
    }

    pub(crate) fn cmp_eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a == b,
            // Python treats bool as a numeric type: True == 1, False == 0.
            (Self::Bool(a), Self::Int(b)) => (if *a { 1 } else { 0 }) == *b,
            (Self::Int(a), Self::Bool(b)) => *a == (if *b { 1 } else { 0 }),
            (Self::Bool(a), Self::Float(b)) => (if *a { 1.0 } else { 0.0 }) == *b,
            (Self::Float(a), Self::Bool(b)) => *a == (if *b { 1.0 } else { 0.0 }),
            (Self::Int(a), Self::Float(b)) => (*a as f64) == *b,
            (Self::Float(a), Self::Int(b)) => *a == (*b as f64),
            (Self::Str(a), Self::Str(b)) => a == b,
            (Self::Tuple(a), Self::Tuple(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(left, right)| left.cmp_eq(right))
            }
            (Self::List(a), Self::List(b)) => {
                let a = a.borrow();
                let b = b.borrow();
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(left, right)| left.cmp_eq(right))
            }
            (Self::Set(a), Self::Set(b)) => {
                let a = a.borrow();
                let b = b.borrow();
                a.len() == b.len()
                    && a.iter().all(|left| b.iter().any(|right| left.cmp_eq(right)))
            }
            (Self::Dict(a), Self::Dict(b)) => {
                let a = a.borrow();
                let b = b.borrow();
                a.len() == b.len()
                    && a.iter().all(|(key, value)| {
                        b.iter().any(|(other_key, other_value)| key.cmp_eq(other_key) && value.cmp_eq(other_value))
                    })
            }
            (Self::Slice(a), Self::Slice(b)) => {
                a.start == b.start && a.stop == b.stop && a.step == b.step
            }
            (
                Self::FunctionRef {
                    name: a_name,
                    is_async: a_async,
                    ..
                },
                Self::FunctionRef {
                    name: b_name,
                    is_async: b_async,
                    ..
                },
            ) => a_name == b_name && a_async == b_async,
            (Self::Class(a), Self::Class(b)) => Rc::ptr_eq(a, b),
            (Self::Instance(a), Self::Instance(b)) => Rc::ptr_eq(a, b),
            (Self::Module(a), Self::Module(b)) => Rc::ptr_eq(a, b),
            (
                Self::BoundMethod {
                    object: a_obj,
                    method_name: a_name,
                },
                Self::BoundMethod {
                    object: b_obj,
                    method_name: b_name,
                },
            ) => a_name == b_name && a_obj.cmp_eq(b_obj),
            (Self::Builtin(a), Self::Builtin(b)) => a == b,
            // Python canvases have no __eq__, so identity comparison.
            (Self::Canvas(a), Self::Canvas(b)) => Rc::ptr_eq(a, b),
            // Python ChitraColor.__eq__ compares the (r, g, b, a) tuple.
            (Self::Color(a), Self::Color(b)) => a == b,
            // AtmaValue has no __eq__ → identity comparison.
            (Self::Atma(a), Self::Atma(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }

    fn cmp_lt(&self, other: &Self) -> Result<bool, VmError> {
        match (self, other) {
            (Self::Int(a), Self::Int(b)) => Ok(a < b),
            (Self::Float(a), Self::Float(b)) => Ok(a < b),
            (Self::Int(a), Self::Float(b)) => Ok((*a as f64) < *b),
            (Self::Float(a), Self::Int(b)) => Ok(*a < (*b as f64)),
            // Python compares bools numerically (True == 1).
            (Self::Bool(a), Self::Bool(b)) => Ok(a < b),
            (Self::Bool(a), Self::Int(b)) => Ok((if *a { 1 } else { 0 }) < *b),
            (Self::Int(a), Self::Bool(b)) => Ok(*a < if *b { 1 } else { 0 }),
            (Self::Str(a), Self::Str(b)) => Ok(a < b),
            _ => Err(VmError::UnsupportedBinary {
                op: "LT",
                left: self.type_name(),
                right: other.type_name(),
            }),
        }
    }

    pub(crate) fn type_name(&self) -> &'static str {
        match self {
            Self::MissingDefault => "missing_default",
            Self::Unset => "unset",
            Self::Null => "null",
            Self::Bool(_) => "bool",
            Self::Int(_) => "int",
            Self::Float(_) => "float",
            Self::Str(_) => "str",
            Self::List(_) => "list",
            Self::Set(_) => "set",
            Self::Tuple(_) => "tuple",
            Self::Dict(_) => "dict",
            Self::Slice(_) => "slice",
            Self::FunctionRef { .. } => "function",
            Self::Class(_) => "class",
            Self::Instance(_) => "instance",
            Self::Module(_) => "module",
            Self::BoundMethod { .. } => "bound_method",
            Self::Builtin(_) => "builtin",
            Self::Iterator(_) => "iterator",
            Self::Canvas(_) => "ChitraCanvas",
            Self::Color(_) => "ChitraColor",
            Self::Atma(_) => "AtmaValue",
            // Python type(...).__name__ for the runtime wrapper classes.
            Self::Coroutine(_) => "VakCoroutine",
            Self::SleepRequestV(_) => "SleepRequest",
            Self::Timer(_) => "Timer",
            Self::PyObject(handle) => match handle.type_name.as_str() {
                "module" => "module",
                "function" | "builtin_function_or_method" | "method" => "function",
                // Non-static type names collapse to "object" (type_name
                // returns &'static str; exotic Python types are rare here).
                _ => "object",
            },
        }
    }

    pub(crate) fn classify(&self) -> String {
        match self {
            Self::MissingDefault => "आन्तरिक".to_string(),
            Self::Unset => "शून्य".to_string(),
            Self::Null => "शून्य".to_string(),
            Self::Bool(_) => "बूलियन".to_string(),
            Self::Int(_) | Self::Float(_) => "संख्या".to_string(),
            Self::Str(_) => "तार".to_string(),
            Self::List(_) => "सूची".to_string(),
            Self::Set(_) => "समुच्चय".to_string(),
            Self::Tuple(_) => "टपल".to_string(),
            Self::Dict(_) => "शब्दकोश".to_string(),
            Self::Slice(_) => "स्लाइस".to_string(),
            Self::Class(class) => class.name.clone(),
            Self::Instance(instance) => {
                let instance = instance.borrow();
                instance.klass.name.clone()
            }
            Self::Module(_) => "मॉड्यूल".to_string(),
            Self::BoundMethod { .. } => "कार्य".to_string(),
            Self::FunctionRef { .. } | Self::Builtin(_) => "कार्य".to_string(),
            Self::Iterator(_) => "पुनरावर्तक".to_string(),
            // Python `_vak_type` falls through to "अज्ञात" for foreign objects.
            Self::Canvas(_) => "अज्ञात".to_string(),
            Self::Color(_) => "अज्ञात".to_string(),
            Self::Atma(_) => "अज्ञात".to_string(),
            Self::Coroutine(_) | Self::SleepRequestV(_) | Self::Timer(_) => "अज्ञात".to_string(),
            Self::PyObject(_) => "अज्ञात".to_string(),
        }
    }

    pub(crate) fn iter_items(&self) -> Result<Vec<Value>, VmError> {
        match self {
            Self::List(items) => Ok(items.borrow().clone()),
            Self::Set(items) => Ok(items.borrow().clone()),
            Self::Tuple(items) => Ok(items.clone()),
            Self::Str(text) => Ok(text.chars().map(|ch| Self::Str(ch.to_string())).collect()),
            Self::Dict(items) => Ok(items.borrow().iter().map(|(key, _)| key.clone()).collect()),
            other => Err(VmError::TypeMismatch {
                expected: "iterable",
                actual: other.type_name(),
            }),
        }
    }

    pub(crate) fn stringify(&self) -> String {
        match self {
            Self::MissingDefault => "<missing-default>".to_string(),
            Self::Unset => "None".to_string(),
            Self::Null => "None".to_string(),
            Self::Bool(true) => "True".to_string(),
            Self::Bool(false) => "False".to_string(),
            Self::Int(value) => value.to_string(),
            Self::Float(value) => {
                let mut text = value.to_string();
                if !text.contains('.') && !text.contains('e') && !text.contains('E') {
                    text.push_str(".0");
                }
                text
            }
            Self::Str(value) => value.clone(),
            // Python's str() of a container equals its repr(), which quotes
            // string elements; only a top-level bare string prints unquoted.
            Self::List(items) => {
                let inner = items
                    .borrow()
                    .iter()
                    .map(Self::repr)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("[{inner}]")
            }
            Self::Set(items) => {
                let mut inner = items.borrow().iter().map(Self::repr).collect::<Vec<_>>();
                inner.sort();
                format!("{{{}}}", inner.join(", "))
            }
            Self::Tuple(items) => {
                let inner = items.iter().map(Self::repr).collect::<Vec<_>>().join(", ");
                if items.len() == 1 {
                    format!("({inner},)")
                } else {
                    format!("({inner})")
                }
            }
            Self::Dict(items) => {
                let inner = items
                    .borrow()
                    .iter()
                    .map(|(key, value)| format!("{}: {}", key.repr(), value.repr()))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{{{inner}}}")
            }
            Self::Slice(slice) => format!(
                "slice({}, {}, {})",
                slice.start.map_or_else(|| "None".to_string(), |v| v.to_string()),
                slice.stop.map_or_else(|| "None".to_string(), |v| v.to_string()),
                slice.step.map_or_else(|| "None".to_string(), |v| v.to_string())
            ),
            Self::FunctionRef { name, .. } => format!("<function {name}>"),
            Self::Class(class) => format!("<वर्ग:{}>", class.name),
            Self::Instance(instance) => {
                let instance = instance.borrow();
                format!("<{} वस्तु>", instance.klass.name)
            }
            Self::Module(module) => format!("<module {}>", module.name),
            Self::BoundMethod { method_name, .. } => format!("<bound_method {method_name}>"),
            Self::Builtin(_) => "<builtin>".to_string(),
            Self::Iterator(_) => "<iterator>".to_string(),
            // Python str(canvas) falls back to the default object repr.
            Self::Canvas(canvas) => canvas.borrow().repr(),
            // Python repr(ChitraColor) → "ChitraColor(r, g, b, a)".
            Self::Color(color) => color.repr(),
            // Python str(AtmaValue) → "value {BHAV} [AVASTHA]".
            Self::Atma(atma) => atma.borrow().to_display(),
            // Python str(VakCoroutine) uses `__repr__` (no `__str__`).
            Self::Coroutine(coro) => coro.borrow().status_repr(),
            Self::SleepRequestV(sleep) => sleep.borrow().repr(),
            Self::Timer(timer) => timer.borrow().repr(),
            // Python str(PythonObjectWrapper) → str(wrapped object).
            Self::PyObject(handle) => handle.py_str().unwrap_or_else(|error| error),
        }
    }

    /// Python `repr()` semantics: containers render their elements through
    /// `repr` (strings get quotes and escapes), a bare string is quoted, and
    /// everything else matches `stringify`.
    pub(crate) fn repr(&self) -> String {
        match self {
            Self::Str(value) => {
                let escaped = value
                    .replace('\\', "\\\\")
                    .replace('\n', "\\n")
                    .replace('\r', "\\r")
                    .replace('\t', "\\t");
                if escaped.contains('\'') && !escaped.contains('"') {
                    format!("\"{escaped}\"")
                } else {
                    format!("'{escaped}'")
                }
            }
            Self::List(items) => {
                let inner = items
                    .borrow()
                    .iter()
                    .map(Self::repr)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("[{inner}]")
            }
            Self::Set(items) => {
                let mut inner = items.borrow().iter().map(Self::repr).collect::<Vec<_>>();
                inner.sort();
                format!("{{{}}}", inner.join(", "))
            }
            Self::Tuple(items) => {
                let inner = items.iter().map(Self::repr).collect::<Vec<_>>().join(", ");
                if items.len() == 1 {
                    format!("({inner},)")
                } else {
                    format!("({inner})")
                }
            }
            Self::Dict(items) => {
                let inner = items
                    .borrow()
                    .iter()
                    .map(|(key, value)| format!("{}: {}", key.repr(), value.repr()))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{{{inner}}}")
            }
            // Python repr(py_bridge wrappers): PythonObjectWrapper and
            // WrappedCallable define __repr__; PythonClassWrapper falls back
            // to a memory address (rendered as a stable descriptive form).
            Self::PyObject(handle) => handle.py_repr(),
            other => other.stringify(),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.stringify())
    }
}

impl VmError {
    /// Attach the resume pc to a green-thread park signal as it unwinds
    /// through the CALL arms (each arm knows the instruction size).
    fn with_park_resume(self, resume_pc: usize) -> Self {
        match self {
            VmError::GreenThreadPark(_) => VmError::GreenThreadPark(resume_pc),
            other => other,
        }
    }

    /// Python's CALL opcode wraps any exception escaping a Python-callable
    /// callee (`Error calling builtin: …`), re-raising VakYieldSignal
    /// untouched. `GreenThreadPark` is this VM's scheduler control flow and
    /// must pass through the same way.
    fn into_builtin_call_error(self) -> Self {
        match self {
            err @ Self::GreenThreadPark(_) => err,
            other => Self::BuiltinCallFailed(other.to_string()),
        }
    }
}

#[derive(Debug, Error)]
pub enum VmError {
    #[error("stack underflow")]
    StackUnderflow,
    #[error("Name not found: {0}")]
    NameNotFound(String),
    #[error("Local variable '{0}' referenced before assignment")]
    LocalUnassigned(String),
    #[error("invalid local slot {0}")]
    InvalidLocalSlot(usize),
    #[error("invalid constant index {0}")]
    InvalidConstantIndex(usize),
    #[error("unsupported opcode 0x{0:02x} at pc {1}")]
    UnsupportedOpcode(u8, usize),
    #[error("unsupported value kind: {0}")]
    UnsupportedValue(&'static str),
    #[error("unsupported binary operation {op} for {left} and {right}")]
    UnsupportedBinary {
        op: &'static str,
        left: &'static str,
        right: &'static str,
    },
    #[error("unsupported unary operation {op} for {actual}")]
    UnsupportedUnary { op: &'static str, actual: &'static str },
    #[error("type mismatch: expected {expected}, got {actual}")]
    TypeMismatch { expected: &'static str, actual: &'static str },
    #[error("division by zero")]
    DivisionByZero,
    // CPython's exact ZeroDivisionError texts per operation kind:
    //   int // 0, int % 0 -> "integer division or modulo by zero"
    //   float // 0.0       -> "float floor division by zero"
    //   float % 0.0        -> "float modulo"
    #[error("integer division or modulo by zero")]
    IntDivisionByZero,
    #[error("float floor division by zero")]
    FloatFloorDivisionByZero,
    #[error("float modulo")]
    FloatModuloByZero,
    #[error("invalid jump target {0}")]
    InvalidJump(isize),
    #[error("unknown function: {0}")]
    UnknownFunction(String),
    #[error("unsupported async function: {0}")]
    UnsupportedAsyncFunction(String),
    #[error("unexpected keyword argument: {0}")]
    UnexpectedKeywordArgument(String),
    #[error("multiple values for argument: {0}")]
    MultipleValuesForArgument(String),
    #[error("missing required argument: {0}")]
    MissingRequiredArgument(String),
    #[error("too many positional arguments for {0}")]
    TooManyPositionalArguments(String),
    #[error("builtin not supported in native runtime yet: {0}")]
    UnsupportedBuiltin(String),
    #[error("Object not callable: {0}")]
    NotCallable(&'static str),
    /// Python's CALL opcode wraps every exception from a Python-callable
    /// callee: `except Exception as e: raise VMError(f"Error calling
    /// builtin: {e}")`. Vak function frames, classes and bound methods take
    /// separate branches and are NOT wrapped — the same distinction applies
    /// here (`call_value` wraps only Builtin and py_bridge PyObject calls).
    #[error("Error calling builtin: {0}")]
    BuiltinCallFailed(String),
    #[error("keyword argument keys must be strings, got {0}")]
    InvalidKeywordKey(&'static str),
    #[error("invalid index type: {0}")]
    InvalidIndexType(&'static str),
    #[error("index out of range")]
    IndexOutOfRange,
    #[error("attribute '{attribute}' not found on {target}")]
    AttributeNotFound { target: String, attribute: String },
    #[error("module not found: {0}")]
    ModuleNotFound(String),
    #[error("could not locate Vak project root for native import bridge")]
    ProjectRootNotFound,
    #[error("could not locate a usable Python interpreter for native import bridge")]
    PythonNotFound,
    #[error("native import bridge failed: {0}")]
    ImportBridgeFailed(String),
    /// Errors surfaced by the पायथन_* bridge with the exact string the
    /// reference VM would raise (py_bridge's PythonBridgeError / plain
    /// Exception carry no prefix, and Vak try/except binds `str(e)`).
    #[error("{0}")]
    PythonBridge(String),
    /// A wrapped Python object raised a raw AttributeError (private name,
    /// missing attr on an unwrapped wrapper): the reference VM's ATTR_GET
    /// opcode swallows it and re-raises this exact message.
    #[error("{0}")]
    PyObjectAttributeError(String),
    #[error("Unhandled exception: {0}")]
    UnhandledException(String),
    /// B3: a Vak `उत्क्षिप` (THROW) that found no handler in the current
    /// frame. Carries the ORIGINAL thrown value so outer frames' catch
    /// blocks receive it unchanged — mirrors Python
    /// `_handle_runtime_exception`, which pushes the exception value to
    /// the nearest active handler across frame unwinding.
    #[error("Unhandled exception: {0}")]
    VakThrow(Value),
    #[error("nonlocal binding not found: {0}")]
    NonlocalBinding(String),
    /// Internal control-flow signal: a green thread body parked on `निद्रा`.
    /// Carries the resume pc (the instruction after the parking call). Never
    /// surfaced to Vak code — the trap handler saves the frame state and
    /// re-raises instead of letting `try/except` catch a scheduler event.
    #[error("green thread parked")]
    GreenThreadPark(usize),
    /// A coroutine's stored failure re-raised at its await point (Python
    /// re-raises the stored exception object).
    #[error("{0}")]
    Raised(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub struct ExecutionResult {
    pub output: String,
    pub top: Option<Value>,
}


/// B7: Python `int()`/`float()` accept every Unicode decimal-digit (Nd)
/// string; Rust's `parse::<i64>()` accepts ASCII only. Translate each Nd
/// code point to its ASCII digit value first (table = all 68 Nd ranges).
fn translate_unicode_digits(text: &str) -> String {
    const ND_RANGES: &[(u32, u32, u32)] = &[
    (0x0030, 0x0039, 48),
    (0x0660, 0x0669, 1632),
    (0x06f0, 0x06f9, 1776),
    (0x07c0, 0x07c9, 1984),
    (0x0966, 0x096f, 2406),
    (0x09e6, 0x09ef, 2534),
    (0x0a66, 0x0a6f, 2662),
    (0x0ae6, 0x0aef, 2790),
    (0x0b66, 0x0b6f, 2918),
    (0x0be6, 0x0bef, 3046),
    (0x0c66, 0x0c6f, 3174),
    (0x0ce6, 0x0cef, 3302),
    (0x0d66, 0x0d6f, 3430),
    (0x0de6, 0x0def, 3558),
    (0x0e50, 0x0e59, 3664),
    (0x0ed0, 0x0ed9, 3792),
    (0x0f20, 0x0f29, 3872),
    (0x1040, 0x1049, 4160),
    (0x1090, 0x1099, 4240),
    (0x17e0, 0x17e9, 6112),
    (0x1810, 0x1819, 6160),
    (0x1946, 0x194f, 6470),
    (0x19d0, 0x19d9, 6608),
    (0x1a80, 0x1a89, 6784),
    (0x1a90, 0x1a99, 6800),
    (0x1b50, 0x1b59, 6992),
    (0x1bb0, 0x1bb9, 7088),
    (0x1c40, 0x1c49, 7232),
    (0x1c50, 0x1c59, 7248),
    (0xa620, 0xa629, 42528),
    (0xa8d0, 0xa8d9, 43216),
    (0xa900, 0xa909, 43264),
    (0xa9d0, 0xa9d9, 43472),
    (0xa9f0, 0xa9f9, 43504),
    (0xaa50, 0xaa59, 43600),
    (0xabf0, 0xabf9, 44016),
    (0xff10, 0xff19, 65296),
    (0x104a0, 0x104a9, 66720),
    (0x10d30, 0x10d39, 68912),
    (0x11066, 0x1106f, 69734),
    (0x110f0, 0x110f9, 69872),
    (0x11136, 0x1113f, 69942),
    (0x111d0, 0x111d9, 70096),
    (0x112f0, 0x112f9, 70384),
    (0x11450, 0x11459, 70736),
    (0x114d0, 0x114d9, 70864),
    (0x11650, 0x11659, 71248),
    (0x116c0, 0x116c9, 71360),
    (0x11730, 0x11739, 71472),
    (0x118e0, 0x118e9, 71904),
    (0x11950, 0x11959, 72016),
    (0x11c50, 0x11c59, 72784),
    (0x11d50, 0x11d59, 73040),
    (0x11da0, 0x11da9, 73120),
    (0x11f50, 0x11f59, 73552),
    (0x16a60, 0x16a69, 92768),
    (0x16ac0, 0x16ac9, 92864),
    (0x16b50, 0x16b59, 93008),
    (0x1d7ce, 0x1d7d7, 120782),
    (0x1d7d8, 0x1d7e1, 120792),
    (0x1d7e2, 0x1d7eb, 120802),
    (0x1d7ec, 0x1d7f5, 120812),
    (0x1d7f6, 0x1d7ff, 120822),
    (0x1e140, 0x1e149, 123200),
    (0x1e2f0, 0x1e2f9, 123632),
    (0x1e4f0, 0x1e4f9, 124144),
    (0x1e950, 0x1e959, 125264),
    (0x1fbf0, 0x1fbf9, 130032),
    ];
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let code = ch as u32;
        let mut translated = false;
        for &(start, end, base) in ND_RANGES {
            if code >= start && code <= end {
                out.push((b'0' + (code - base) as u8) as char);
                translated = true;
                break;
            }
        }
        if !translated {
            out.push(ch);
        }
    }
    out
}

fn parse_int_like(text: &str) -> Result<i64, ()> {
    translate_unicode_digits(text.trim()).parse::<i64>().map_err(|_| ())
}

fn parse_float_like(text: &str) -> Result<f64, ()> {
    translate_unicode_digits(text.trim()).parse::<f64>().map_err(|_| ())
}

pub struct Vm {
    output: String,
    globals: BTreeMap<String, Value>,
    module_cache: BTreeMap<String, Rc<VakModule>>,
    /// Per-VM AtmaLipi engine history (Python `AtmaLipiEngine.history`).
    pub atma_history: Vec<crate::atmalipi::AtmaHandle>,
    /// Per-VM सान्समैटिक proof engine (Python module-level `_sansmatic`).
    pub sansmatic: crate::sansmatic::SansmaticEngine,
    /// The top-level program ABI. Python resolves a function tuple by
    /// scanning the current frame's bytecode first and then `frames[0]`
    /// (the root program bytecode) — `_resolve_function_bytecode`. A
    /// program-defined function passed into an imported module (e.g. a
    /// callback handed to `event_loop`) carries `root: None`, so the call
    /// site inside the module must fall back to this root to find it.
    program_root: Option<Rc<BytecodeAbi>>,
    /// Event loop driving coroutine scheduling (Python `EventLoop.current()`).
    event_loop: EventLoopState,
    /// Cooperative green threads spawned by `धागा_शुरू`.
    green_threads: Vec<GreenThread>,
    thread_counter: usize,
    /// Index into `green_threads` while a green thread body runs.
    active_green_thread: Option<usize>,
    /// Virtual clock (seconds) for cooperative thread scheduling — main
    /// sleeps and parked-thread wakes share it (Python threads experience
    /// the same real timeline; the GIL serializes their observable order).
    green_clock: f64,
    /// Persistent Python interpreter behind the पायथन_* bridge, spawned
    /// lazily on the first bridge call (Python VM: py_bridge in-process).
    py_session: Option<Rc<RefCell<PySession>>>,
}

impl Vm {
    pub fn new() -> Self {
        Self {
            output: String::new(),
            globals: BTreeMap::new(),
            module_cache: BTreeMap::new(),
            program_root: None,
            atma_history: Vec::new(),
            sansmatic: crate::sansmatic::SansmaticEngine::new(),
            event_loop: EventLoopState::default(),
            green_threads: Vec::new(),
            thread_counter: 0,
            active_green_thread: None,
            green_clock: 0.0,
            py_session: None,
        }
    }

    pub fn run_envelope(envelope: &AbiEnvelope) -> Result<ExecutionResult, VmError> {
        let mut vm = Self::new();
        vm.run(Rc::new(envelope.bytecode.clone()))
    }

    /// Output emitted so far (also populated when execution ends in an error),
    /// so hosts can mirror the Python VM's behavior of printing partial output
    /// before surfacing a runtime error.
    pub fn output(&self) -> &str {
        &self.output
    }

    pub fn run(&mut self, bytecode: Rc<BytecodeAbi>) -> Result<ExecutionResult, VmError> {
        self.program_root = Some(Rc::clone(&bytecode));
        let top = self.execute_bytecode(
            &bytecode,
            &bytecode,
            vec![Value::Unset; bytecode.var_names.len()],
            true,
            None,
            None,
            BTreeMap::new(),
            None,
            None,
        )?;
        // Python joins non-daemon threads when the interpreter exits, so any
        // green thread parked at `निद्रा` gets to finish before the run ends.
        self.join_green_threads(&bytecode)?;

        Ok(ExecutionResult {
            output: self.output.clone(),
            top,
        })
    }

    /// Memoized `Value::from_abi` for one constant/defaults-pool entry.
    /// The Python VM shares `constants[idx]` between every LOAD_CONST of
    /// the same index; the Rust VM rebuilt the Value on each execution,
    /// which dominated the self-hosting compile workload and diverged from
    /// the reference if program code mutated a loaded container. Pool
    /// entries are immutable after load, so conversion happens once per
    /// `BytecodeAbi`. `CallableRef` entries bypass this cache — their
    /// hydration is frame-dependent (closure capture).
    fn cached_abi_value(
        cache: &RefCell<Vec<Option<Value>>>,
        index: usize,
        abi_value: &AbiValue,
    ) -> Result<Value, VmError> {
        if matches!(abi_value, AbiValue::CallableRef { .. }) {
            return Value::from_abi(abi_value);
        }
        let mut guard = cache.borrow_mut();
        if guard.len() <= index {
            guard.resize(index + 1, None);
        }
        if let Some(value) = guard[index].as_ref() {
            return Ok(value.clone());
        }
        let value = Value::from_abi(abi_value)?;
        guard[index] = Some(value.clone());
        Ok(value)
    }

    fn execute_bytecode(
        &mut self,
        bytecode: &BytecodeAbi,
        root: &BytecodeAbi,
        mut locals: Vec<Value>,
        is_top_level: bool,
        module_env: Option<ModuleEnv>,
        env: Option<ClosureEnv>,
        mut frame_cells: BTreeMap<usize, CellHandle>,
        // Set while executing a coroutine body, so the `AWAIT` opcode can
        // suspend into the coroutine object (Python `_execute`'s
        // `active_coroutine` parameter).
        coroutine_ctx: Option<CoroutineRef>,
        // Saved `AWAIT` suspension state to resume from (Python
        // `_resume_coroutine` restoring the coroutine's frame).
        resume: Option<ResumeState>,
    ) -> Result<Option<Value>, VmError> {
        let code = &bytecode.code;
        let (mut stack, mut pc, mut handlers) = match resume {
            Some(state) => (state.stack, state.pc, state.handlers),
            None => (Vec::new(), 0, Vec::new()),
        };
        // Opcode tracing for diagnostics (VAKVM_TRACE=1), mirroring the
        // Python VM's debug mode.
        let trace = env::var("VAKVM_TRACE").map(|v| v == "1").unwrap_or(false);

        macro_rules! trap {
            ($expr:expr) => {
                match $expr {
                    Ok(value) => value,
                    Err(err) => {
                        // Scheduler control flow must not be catchable by Vak
                        // try/except (Python's time.sleep is likewise not an
                        // exception at all).
                        if let VmError::GreenThreadPark(resume_pc) = err {
                            if let Some(active) = &coroutine_ctx {
                                // Save the thread body frame exactly like the
                                // AWAIT suspend does: resume after the parking
                                // call with `None` (the sleep result) pushed.
                                let mut state = active.borrow_mut();
                                state.suspended = true;
                                state.pc = resume_pc;
                                state.stack = std::mem::take(&mut stack);
                                state.stack.push(Value::Null);
                                state.handlers = std::mem::take(&mut handlers);
                                state.locals = std::mem::take(&mut locals);
                                state.frame_cells = std::mem::take(&mut frame_cells);
                            }
                            return Err(VmError::GreenThreadPark(resume_pc));
                        }
                        if let VmError::VakThrow(throw_value) = err {
                            // Explicit Vak throw crossing a frame boundary:
                            // deliver the original value, not a stringified
                            // wrapper (Python parity).
                            if let Some(handler_pc) = handlers.pop() {
                                stack.push(throw_value);
                                pc = handler_pc;
                                continue;
                            }
                            return Err(VmError::VakThrow(throw_value));
                        }
                        if let Some(handler_pc) = handlers.pop() {
                            stack.push(Value::Str(err.to_string()));
                            pc = handler_pc;
                            continue;
                        }
                        return Err(err);
                    }
                }
            };
        }

        while pc < code.len() {
            if trace {
                eprintln!(
                    "[vakvm] {} pc={} op={:#04x} stack={}",
                    bytecode.name,
                    pc,
                    code[pc],
                    stack.len()
                );
            }
            match code[pc] {
                0x01 => {
                    let idx = read_u16(code, pc + 1)? as usize;
                    let abi_value = bytecode
                        .constants
                        .get(idx)
                        .ok_or(VmError::InvalidConstantIndex(idx))?;
                    // Function creation: if the callable closes over names from
                    // this frame (Python closure_names ∪ nonlocal_names), box
                    // the captured slots into shared cells now.
                    if let AbiValue::CallableRef {
                        callable_kind,
                        name,
                        is_async,
                    } = abi_value
                    {
                        if callable_kind == "function" {
                            if let Some(func_bc) = find_function(root, name) {
                                let mut required: BTreeSet<String> =
                                    func_bc.closure_names.clone();
                                required.extend(func_bc.nonlocal_names.iter().cloned());
                                if !required.is_empty() {
                                    let mut captured: BTreeMap<String, CellHandle> =
                                        BTreeMap::new();
                                    // Names this frame itself captured from an
                                    // enclosing scope stay shared (grandparent chain).
                                    if let Some(env) = &env {
                                        for (captured_name, cell) in env.borrow().iter() {
                                            if required.contains(captured_name) {
                                                captured.insert(
                                                    captured_name.clone(),
                                                    cell.clone(),
                                                );
                                            }
                                        }
                                    }
                                    for (slot, local_name) in bytecode.var_names.iter().enumerate()
                                    {
                                        if !required.contains(local_name)
                                            || captured.contains_key(local_name)
                                        {
                                            continue;
                                        }
                                        let cell = match frame_cells.get(&slot) {
                                            Some(existing) => existing.clone(),
                                            None => {
                                                let current = locals
                                                    .get(slot)
                                                    .cloned()
                                                    .unwrap_or(Value::Null);
                                                let cell = Rc::new(RefCell::new(current));
                                                frame_cells.insert(slot, cell.clone());
                                                cell
                                            }
                                        };
                                        captured.insert(local_name.clone(), cell);
                                    }
                                    stack.push(Value::FunctionRef {
                                        name: name.clone(),
                                        is_async: is_async.unwrap_or(false),
                                        root: None,
                                        module_env: None,
                                        env: Some(Rc::new(RefCell::new(captured))),
                                    });
                                    pc += 3;
                                    continue;
                                }
                            }
                        }
                    }
                    if matches!(abi_value, AbiValue::CallableRef { .. }) {
                        stack.push(trap!(Value::from_abi(abi_value)));
                    } else {
                        // Memoized conversion (Python pushes the shared
                        // constant object; see BytecodeAbi::constants_values).
                        stack.push(trap!(Self::cached_abi_value(
                            &bytecode.constants_values,
                            idx,
                            abi_value,
                        )));
                    }
                    pc += 3;
                }
                0x02 => {
                    let slot = code[pc + 1] as usize;
                    let name = bytecode
                        .var_names
                        .get(slot)
                        .ok_or(VmError::InvalidLocalSlot(slot))?;
                    // Python resolution order (_load_named_value): for global
                    // names (module frames and `चर global`), the globals dict
                    // wins BEFORE the (possibly stale) local slot; otherwise
                    // the local slot, then module env, globals, imported
                    // module attrs, and builtins.
                    let is_global_name = is_top_level
                        || bytecode.global_names.iter().any(|global| global == name);
                    let mut value = match frame_cells.get(&slot) {
                        // Hydrated closure cells hold the live shared value.
                        Some(cell) => cell.borrow().clone(),
                        None => {
                            if is_global_name {
                                match self.globals.get(name) {
                                    Some(global) => global.clone(),
                                    None => locals
                                        .get(slot)
                                        .cloned()
                                        .ok_or(VmError::InvalidLocalSlot(slot))?,
                                }
                            } else {
                                locals
                                    .get(slot)
                                    .cloned()
                                    .ok_or(VmError::InvalidLocalSlot(slot))?
                            }
                        }
                    };
                    // B7: Python `_load_named_value` — the fallback chain runs
                    // ONLY for never-assigned slots (UNSET); a stored Null is a
                    // real value and is returned as-is.
                    if value.is_unset() {
                        if let Some(env) = &env {
                            // Closure lookup by name (Python closure_env).
                            if let Some(cell) = env.borrow().get(name) {
                                let found = cell.borrow().clone();
                                if !found.is_null() && !found.is_unset() {
                                    value = found;
                                }
                            }
                        }
                    }
                    if value.is_unset() {
                        if let Some(env) = &module_env {
                            // Python resolves bare names through the function's
                            // module_env (closure) BEFORE the caller's globals.
                            if let Some(found) = env.borrow().get(name) {
                                value = found.clone();
                            }
                        }
                    }
                    if value.is_unset() {
                        // Python's final gate: globals/imported/builtins only
                        // for names that are NOT declared locals of this frame
                        // (or are global names); a declared local raises.
                        let in_local_names = bytecode
                            .local_names
                            .iter()
                            .any(|local| local == name);
                        if !in_local_names || is_global_name {
                            if let Some(global) = self.globals.get(name) {
                                value = global.clone();
                            } else if let Some(imported) =
                                lookup_imported_module_attr(&locals, name)
                            {
                                // Python `_load_named_value` falls back to scanning
                                // the frame's locals for imported module attributes
                                // (`आयात ganit_vistarit` then bare `निरपेक्ष(...)`).
                                value = imported;
                            } else if let Some(builtin) = Builtin::from_name(name) {
                                value = Value::Builtin(builtin);
                            } else {
                                return Err(VmError::NameNotFound(name.clone()));
                            }
                        } else {
                            return Err(VmError::LocalUnassigned(name.clone()));
                        }
                    }
                    stack.push(value);
                    pc += 2;
                }
                0x03 => {
                    let slot = code[pc + 1] as usize;
                    let value = pop(&mut stack)?;
                    let name = bytecode
                        .var_names
                        .get(slot)
                        .cloned()
                        .ok_or(VmError::InvalidLocalSlot(slot))?;
                    // Python `_store_named_value`: `अस्थानिक` (nonlocal) writes
                    // through the shared closure cell and returns early.
                    if bytecode.nonlocal_names.contains(&name) {
                        let cell = match &env {
                            Some(env) => env.borrow().get(&name).cloned(),
                            None => None,
                        };
                        let Some(cell) = cell else {
                            return Err(VmError::NonlocalBinding(name));
                        };
                        *cell.borrow_mut() = value.clone();
                        if let Some(local) = locals.get_mut(slot) {
                            *local = value;
                        }
                        pc += 2;
                        continue;
                    }
                    // Captured closure slots write through their shared cell.
                    if let Some(cell) = frame_cells.get(&slot) {
                        *cell.borrow_mut() = value.clone();
                    }
                    if let Some(local) = locals.get_mut(slot) {
                        *local = value.clone();
                    } else {
                        return Err(VmError::InvalidLocalSlot(slot));
                    }
                    if is_top_level || bytecode.global_names.iter().any(|global| global == &name) {
                        self.globals.insert(name, value);
                    }
                    pc += 2;
                }
                0x04 => {
                    trap!(pop(&mut stack));
                    pc += 1;
                }
                0x05 => {
                    let value = stack.last().cloned().ok_or(VmError::StackUnderflow)?;
                    stack.push(value);
                    pc += 1;
                }
                0x06 => {
                    let len = stack.len();
                    if len < 2 {
                        return Err(VmError::StackUnderflow);
                    }
                    stack.swap(len - 1, len - 2);
                    pc += 1;
                }
                0x10 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(trap!(left.add(right)));
                    pc += 1;
                }
                0x11 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(trap!(left.sub(right)));
                    pc += 1;
                }
                0x12 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(trap!(left.mul(right)));
                    pc += 1;
                }
                0x13 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(trap!(left.div(right)));
                    pc += 1;
                }
                0x14 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(trap!(left.modulo(right)));
                    pc += 1;
                }
                0x15 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(trap!(left.pow(right)));
                    pc += 1;
                }
                0x16 => {
                    let value = trap!(pop(&mut stack));
                    stack.push(trap!(value.neg()));
                    pc += 1;
                }
                0x17 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(trap!(left.idiv(right)));
                    pc += 1;
                }
                0x18 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(trap!(bitwise(&left, &right, "&", |a, b| a & b)));
                    pc += 1;
                }
                0x19 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(trap!(bitwise(&left, &right, "|", |a, b| a | b)));
                    pc += 1;
                }
                0x1a => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(trap!(bitwise(&left, &right, "^", |a, b| a ^ b)));
                    pc += 1;
                }
                0x1b => {
                    let value = trap!(pop(&mut stack));
                    stack.push(trap!(bitwise_not(&value)));
                    pc += 1;
                }
                0x1c => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(trap!(shift(&left, &right, "<<", true)));
                    pc += 1;
                }
                0x1d => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(trap!(shift(&left, &right, ">>", false)));
                    pc += 1;
                }
                0x20 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(Value::Bool(left.cmp_eq(&right)));
                    pc += 1;
                }
                0x21 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(Value::Bool(!left.cmp_eq(&right)));
                    pc += 1;
                }
                0x22 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(Value::Bool(trap!(left.cmp_lt(&right))));
                    pc += 1;
                }
                0x23 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(Value::Bool(trap!(right.cmp_lt(&left))));
                    pc += 1;
                }
                0x24 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(Value::Bool(!trap!(right.cmp_lt(&left))));
                    pc += 1;
                }
                0x25 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    stack.push(Value::Bool(!trap!(left.cmp_lt(&right))));
                    pc += 1;
                }
                0x26 => {
                    let container = trap!(pop(&mut stack));
                    let needle = trap!(pop(&mut stack));
                    let contains = match &container {
                        Value::Str(text) => text.contains(&needle.stringify()),
                        Value::List(items) => items.borrow().iter().any(|item| item.cmp_eq(&needle)),
                        Value::Set(items) => items.borrow().iter().any(|item| item.cmp_eq(&needle)),
                        Value::Tuple(items) => items.iter().any(|item| item.cmp_eq(&needle)),
                        Value::Dict(items) => items.borrow().iter().any(|(key, _)| key.cmp_eq(&needle)),
                        other => {
                            return Err(VmError::TypeMismatch {
                                expected: "container",
                                actual: other.type_name(),
                            })
                        }
                    };
                    stack.push(Value::Bool(contains));
                    pc += 1;
                }
                0x30 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    // Python "a and b" yields an operand, not a bool:
                    // falsy left returns left, otherwise right.
                    stack.push(if left.truthy() { right } else { left });
                    pc += 1;
                }
                0x31 => {
                    let right = trap!(pop(&mut stack));
                    let left = trap!(pop(&mut stack));
                    // Python "a or b": truthy left returns left, otherwise right.
                    stack.push(if left.truthy() { left } else { right });
                    pc += 1;
                }
                0x32 => {
                    let value = trap!(pop(&mut stack));
                    stack.push(Value::Bool(!value.truthy()));
                    pc += 1;
                }
                0x40 => {
                    let offset = read_i16(code, pc + 1)? as isize;
                    pc = jump_target(pc, 3, offset, code.len())?;
                }
                0x41 => {
                    let offset = read_i16(code, pc + 1)? as isize;
                    let cond = trap!(pop(&mut stack));
                    if cond.truthy() {
                        pc = jump_target(pc, 3, offset, code.len())?;
                    } else {
                        pc += 3;
                    }
                }
                0x42 => {
                    let offset = read_i16(code, pc + 1)? as isize;
                    let cond = trap!(pop(&mut stack));
                    if !cond.truthy() {
                        pc = jump_target(pc, 3, offset, code.len())?;
                    } else {
                        pc += 3;
                    }
                }
                0x50 | 0x56 => {
                    let argc = code[pc + 1] as usize;
                    let kwargs = if code[pc] == 0x56 {
                        trap!(pop_kwargs(&mut stack))
                    } else {
                        BTreeMap::new()
                    };
                    let args = trap!(pop_n(&mut stack, argc));
                    let callee = trap!(pop(&mut stack));
                    let result = trap!(self
                        .call_value(callee, args, kwargs, root, coroutine_ctx.is_some())
                        .map_err(|err| err.with_park_resume(pc + 2)));
                    stack.push(result);
                    pc += 2;
                }
                0x51 => return Ok(Some(trap!(pop(&mut stack)))),
                0x52 => return Ok(Some(Value::Null)),
                0x53 => {
                    let class_name = trap!(pop(&mut stack));
                    let parent = trap!(pop(&mut stack));
                    let class_name = class_name.stringify();
                    let class_bc = bytecode
                        .functions
                        .get(&class_name)
                        .ok_or_else(|| VmError::UnknownFunction(class_name.clone()))?;

                    let mut methods = match parent {
                        Value::Class(parent_class) => parent_class.methods.clone(),
                        Value::Null => BTreeMap::new(),
                        other => {
                            return Err(VmError::TypeMismatch {
                                expected: "class or null",
                                actual: other.type_name(),
                            })
                        }
                    };
                    for (method_name, method_bc) in &class_bc.functions {
                        methods.insert(method_name.clone(), method_bc.clone());
                    }

                    // Python's BUILD_CLASS snapshots the defining frame's set
                    // locals plus the VM globals into `class_namespace` and
                    // hands it to every method as its closure environment.
                    let class_env: ModuleEnv = match &module_env {
                        Some(env) => Rc::clone(env),
                        None => {
                            let mut namespace = self.globals.clone();
                            for (index, name) in bytecode.var_names.iter().enumerate() {
                                if let Some(value) = locals.get(index) {
                                    if !value.is_null() {
                                        namespace.insert(name.clone(), value.clone());
                                    }
                                }
                            }
                            Rc::new(RefCell::new(namespace))
                        }
                    };

                    stack.push(Value::Class(Rc::new(VakClass {
                        name: class_name,
                        methods,
                        root: Some(Rc::new(root.clone())),
                        module_env: Some(class_env),
                    })));
                    pc += 1;
                }
                0x54 | 0x57 => {
                    let argc = code[pc + 1] as usize;
                    let kwargs = if code[pc] == 0x57 {
                        trap!(pop_kwargs(&mut stack))
                    } else {
                        BTreeMap::new()
                    };
                    let args = trap!(pop_n(&mut stack, argc));
                    let method_name = trap!(pop(&mut stack)).stringify();
                    let object = trap!(pop(&mut stack));
                    let result = trap!(self.call_method_named(object, &method_name, args, kwargs, root));
                    stack.push(result);
                    pc += 2;
                }
                0x55 => {
                    let count = code[pc + 1] as usize;
                    let values = trap!(pop_n(&mut stack, count));
                    let joined = values
                        .iter()
                        .map(Value::stringify)
                        .collect::<Vec<_>>()
                        .join("");
                    stack.push(Value::Str(joined));
                    pc += 2;
                }
                0x60 => {
                    let count = code[pc + 1] as usize;
                    let items = trap!(pop_n(&mut stack, count));
                    stack.push(Value::List(Rc::new(RefCell::new(items))));
                    pc += 2;
                }
                0x61 => {
                    let count = code[pc + 1] as usize;
                    let mut pairs: Vec<(Value, Value)> = Vec::with_capacity(count);
                    for _ in 0..count {
                        let key = trap!(pop(&mut stack));
                        let value = trap!(pop(&mut stack));
                        pairs.push((key, value));
                    }
                    // Entries arrive in pop order (reverse of source order);
                    // restore source order first.
                    pairs.reverse();
                    // Python dict semantics: a later literal with an equal key
                    // overwrites the value while keeping the first position.
                    let mut merged: Vec<(Value, Value)> = Vec::with_capacity(pairs.len());
                    for (key, value) in pairs {
                        match merged
                            .iter_mut()
                            .find(|(existing, _)| existing.cmp_eq(&key))
                        {
                            Some(slot) => slot.1 = value,
                            None => merged.push((key, value)),
                        }
                    }
                    stack.push(Value::Dict(Rc::new(RefCell::new(merged))));
                    pc += 2;
                }
                0x6f => {
                    let count = code[pc + 1] as usize;
                    let items = trap!(pop_n(&mut stack, count));
                    let mut unique = Vec::new();
                    for item in items {
                        if !unique.iter().any(|existing: &Value| existing.cmp_eq(&item)) {
                            unique.push(item);
                        }
                    }
                    stack.push(Value::Set(Rc::new(RefCell::new(unique))));
                    pc += 2;
                }
                0x62 => {
                    let index = trap!(pop(&mut stack));
                    let object = trap!(pop(&mut stack));
                    stack.push(trap!(index_get(&object, &index)));
                    pc += 1;
                }
                0x6c => {
                    let step = trap!(pop(&mut stack));
                    let stop = trap!(pop(&mut stack));
                    let start = trap!(pop(&mut stack));
                    stack.push(Value::Slice(make_slice_value(&start, &stop, &step)?));
                    pc += 1;
                }
                0x63 => {
                    let value = trap!(pop(&mut stack));
                    let index = trap!(pop(&mut stack));
                    let object = trap!(pop(&mut stack));
                    trap!(index_set(&object, &index, value));
                    pc += 1;
                }
                0x64 => {
                    let attr_index = read_u16(code, pc + 1)? as usize;
                    let attr_abi = bytecode
                        .constants
                        .get(attr_index)
                        .ok_or(VmError::InvalidConstantIndex(attr_index))?;
                    let attr_name = trap!(Self::cached_abi_value(
                        &bytecode.constants_values,
                        attr_index,
                        attr_abi,
                    ))
                    .stringify();
                    let object = trap!(pop(&mut stack));
                    let value = trap!(get_attr(object, &attr_name));
                    stack.push(value);
                    pc += 3;
                }
                0x65 => {
                    let attr_index = read_u16(code, pc + 1)? as usize;
                    let attr_abi = bytecode
                        .constants
                        .get(attr_index)
                        .ok_or(VmError::InvalidConstantIndex(attr_index))?;
                    let attr_name = trap!(Self::cached_abi_value(
                        &bytecode.constants_values,
                        attr_index,
                        attr_abi,
                    ))
                    .stringify();
                    let value = trap!(pop(&mut stack));
                    let object = trap!(pop(&mut stack));
                    trap!(set_attr(&object, &attr_name, value));
                    pc += 3;
                }
                0x66 => {
                    let iterable = trap!(pop(&mut stack));
                    let items = trap!(iterable.iter_items());
                    stack.push(Value::Iterator(Rc::new(RefCell::new(IterState {
                        items,
                        index: 0,
                    }))));
                    pc += 1;
                }
                0x67 => {
                    let offset = read_i16(code, pc + 1)? as isize;
                    match stack.last().cloned() {
                        Some(Value::Iterator(iter_ref)) => {
                            let mut iter = iter_ref.borrow_mut();
                            if iter.index < iter.items.len() {
                                let item = iter.items[iter.index].clone();
                                iter.index += 1;
                                drop(iter);
                                stack.push(item);
                                pc += 3;
                            } else {
                                drop(iter);
                                trap!(pop(&mut stack));
                                pc = jump_target(pc, 3, offset, code.len())?;
                            }
                        }
                        Some(other) => {
                            return Err(VmError::TypeMismatch {
                                expected: "iterator",
                                actual: other.type_name(),
                            })
                        }
                        None => return Err(VmError::StackUnderflow),
                    }
                }
                0x68 => {
                    let offset = read_i16(code, pc + 1)? as isize;
                    handlers.push(jump_target(pc, 3, offset, code.len())?);
                    pc += 3;
                }
                0x69 => {
                    handlers.pop();
                    pc += 1;
                }
                0x6a => {
                    let value = trap!(pop(&mut stack));
                    if let Some(handler_pc) = handlers.pop() {
                        stack.push(value);
                        pc = handler_pc;
                    } else {
                        // No handler in this frame: propagate the original
                        // value to the caller (Python parity), where the
                        // caller's trap unwinds to its own handlers.
                        return Err(VmError::VakThrow(value));
                    }
                }
                0x6b => {
                    let idx = read_u16(code, pc + 1)? as usize;
                    let module_name = bytecode
                        .constants
                        .get(idx)
                        .ok_or(VmError::InvalidConstantIndex(idx))?
                        .clone();
                    let module_name = trap!(Value::from_abi(&module_name)).stringify();
                    let module = trap!(self.import_module(&module_name, bytecode));
                    stack.push(Value::Module(module));
                    pc += 3;
                }
                0x6d => {
                    let value = trap!(pop(&mut stack));
                    let list = stack
                        .get(stack.len().saturating_sub(2))
                        .cloned()
                        .ok_or(VmError::StackUnderflow)?;
                    match list {
                        Value::List(items) => items.borrow_mut().push(value),
                        other => {
                            return Err(VmError::TypeMismatch {
                                expected: "list",
                                actual: other.type_name(),
                            })
                        }
                    }
                    pc += 1;
                }
                0x6e => {
                    let count = code[pc + 1] as usize;
                    let sequence = trap!(pop(&mut stack));
                    let items = trap!(sequence.iter_items());
                    if items.len() != count {
                        return Err(VmError::TypeMismatch {
                            expected: "sequence with matching arity",
                            actual: sequence.type_name(),
                        });
                    }
                    for item in items.into_iter().rev() {
                        stack.push(item);
                    }
                    pc += 2;
                }
                0x70 => {
                    let value = trap!(pop(&mut stack));
                    self.output.push_str(&value.stringify());
                    pc += 1;
                }
                0x71 => {
                    let idx = read_u16(code, pc + 1)? as usize;
                    let argc = *code
                        .get(pc + 3)
                        .ok_or(VmError::InvalidJump((pc + 3) as isize))? as usize;
                    let args = pop_n(&mut stack, argc)?;
                    let builtin_name = CALL_BUILTIN_NAMES
                        .get(idx)
                        .ok_or_else(|| VmError::UnsupportedBuiltin(format!("index {idx}")))?;
                    let builtin = Builtin::from_name(builtin_name)
                        .unwrap_or_else(|| Builtin::Unsupported((*builtin_name).to_string()));
                    let result = trap!(self
                        .call_builtin(builtin, args, BTreeMap::new(), root, coroutine_ctx.is_some())
                        .map_err(|err| err.with_park_resume(pc + 4)));
                    stack.push(result);
                    pc += 4;
                }
                0x72 => {
                    let count = code[pc + 1] as usize;
                    let items = trap!(pop_n(&mut stack, count));
                    stack.push(Value::Tuple(items));
                    pc += 2;
                }
                0x82 => {
                    let object = trap!(pop(&mut stack));
                    let cleanup_result = match &object {
                        Value::Instance(instance) => {
                            let class = instance.borrow().klass.clone();
                            if class.methods.contains_key("__exit__") {
                                self.call_method_named(
                                    object.clone(),
                                    "__exit__",
                                    vec![Value::Null, Value::Null, Value::Null],
                                    BTreeMap::new(),
                                    root,
                                )
                            } else if class.methods.contains_key("बंद_कर") {
                                self.call_method_named(object.clone(), "बंद_कर", Vec::new(), BTreeMap::new(), root)
                            } else {
                                Ok(Value::Null)
                            }
                        }
                        _ => Ok(Value::Null),
                    };
                    let _ = trap!(cleanup_result);
                    pc += 1;
                }
                // 0x81 AWAIT (Python `_handle_await`): resolve or suspend an
                // await expression. 0x80 MAKE_COROUTINE is deliberately not
                // implemented — the Python VM has no handler for it either
                // (the compiler marks coroutines through `('coroutine', …)`
                // constants instead), so both VMs reject it identically.
                0x81 => {
                    let awaitable = trap!(pop(&mut stack));
                    match awaitable {
                        Value::Coroutine(target) => {
                            let (t_completed, t_result, t_name) = {
                                let t = target.borrow();
                                (t.completed, t.result.clone(), t.name.clone())
                            };
                            if t_completed {
                                match t_result {
                                    Some(Ok(value)) => stack.push(value),
                                    // Python pushes the stored exception
                                    // object for an already-completed errored
                                    // coroutine; the closest native value is
                                    // its message string.
                                    Some(Err(error)) => stack.push(Value::Str(error)),
                                    None => stack.push(Value::Null),
                                }
                                pc += 1;
                            } else if let Some(active) = &coroutine_ctx {
                                // Suspend: waiting_on = target, schedule the
                                // target as a task (Python `_handle_await`'s
                                // VakCoroutine-in-coroutine branch).
                                {
                                    let mut state = active.borrow_mut();
                                    state.waiting_on = Some(Rc::clone(&target));
                                    state.suspended = true;
                                    state.pc = pc + 1;
                                    state.stack = std::mem::take(&mut stack);
                                    state.handlers = std::mem::take(&mut handlers);
                                    state.locals = std::mem::take(&mut locals);
                                    state.frame_cells = std::mem::take(&mut frame_cells);
                                }
                                self.event_loop_create_task(Rc::clone(&target), &t_name);
                                return Ok(None);
                            } else {
                                // Top-level await: run the event loop to
                                // completion (Python `run_until_complete`).
                                let result = trap!(self.run_event_loop_until_complete(
                                    Rc::clone(&target),
                                    root,
                                ));
                                stack.push(result);
                                pc += 1;
                            }
                        }
                        Value::SleepRequestV(request) => {
                            let ready = request.borrow().ready;
                            if ready {
                                stack.push(Value::Null);
                                pc += 1;
                            } else if let Some(active) = &coroutine_ctx {
                                let wake_time = request.borrow().wake_time;
                                {
                                    let mut state = active.borrow_mut();
                                    state.suspended = true;
                                    state.pc = pc + 1;
                                    state.stack = std::mem::take(&mut stack);
                                    state.handlers = std::mem::take(&mut handlers);
                                    state.locals = std::mem::take(&mut locals);
                                    state.frame_cells = std::mem::take(&mut frame_cells);
                                }
                                self.event_loop.sleeping.push((
                                    wake_time,
                                    Rc::clone(active),
                                    Rc::clone(&request),
                                ));
                                return Ok(None);
                            } else {
                                // Top-level sleep: Python blocks the caller
                                // (`time.sleep(delay)`) and pushes None.
                                let delay = request.borrow().seconds.max(0.0);
                                std::thread::sleep(std::time::Duration::from_secs_f64(delay));
                                request.borrow_mut().ready = true;
                                stack.push(Value::Null);
                                pc += 1;
                            }
                        }
                        other => {
                            // Python: awaiting a non-awaitable pushes it back
                            // unchanged.
                            stack.push(other);
                            pc += 1;
                        }
                    }
                }
                0xff => break,
                opcode => return Err(VmError::UnsupportedOpcode(opcode, pc)),
            }
        }

        Ok(stack.last().cloned())
    }

    fn invoke_function_ref(
        &mut self,
        function: &BytecodeAbi,
        function_root: &BytecodeAbi,
        module_env: Option<ModuleEnv>,
        env: Option<ClosureEnv>,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
    ) -> Result<Value, VmError> {
        let (locals, frame_cells) = self.prepare_call_state(function, args, kwargs, env.as_ref())?;
        Ok(self
            .execute_bytecode(
                function,
                function_root,
                locals,
                false,
                module_env,
                env,
                frame_cells,
                None,
                None,
            )?
            .unwrap_or(Value::Null))
    }

    /// Bind arguments and hydrate closure cells for a fresh function frame —
    /// the shared first half of `_materialize_callable` in the Python VM.
    fn prepare_call_state(
        &mut self,
        function: &BytecodeAbi,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
        env: Option<&ClosureEnv>,
    ) -> Result<(Vec<Value>, BTreeMap<usize, CellHandle>), VmError> {
        let locals = self.bind_call_arguments_with_receiver(function, args, kwargs, None)?;
        let mut frame_cells: BTreeMap<usize, CellHandle> = BTreeMap::new();
        if let Some(env) = env {
            let mut required: BTreeSet<String> = function.closure_names.clone();
            required.extend(function.nonlocal_names.iter().cloned());
            let env_ref = env.borrow();
            for (index, local_name) in function.var_names.iter().enumerate() {
                if required.contains(local_name) {
                    if let Some(cell) = env_ref.get(local_name) {
                        frame_cells.insert(index, cell.clone());
                    }
                }
            }
        }
        Ok((locals, frame_cells))
    }

    /// Python `_materialize_callable`'s async branch: calling an
    /// `अतुल्यकालिक कर्म` returns a `VakCoroutine` without executing it.
    fn materialize_coroutine(
        &mut self,
        name: String,
        function_root: Option<Rc<BytecodeAbi>>,
        module_env: Option<ModuleEnv>,
        env: Option<ClosureEnv>,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
        current_root: &BytecodeAbi,
    ) -> Result<Value, VmError> {
        let root_rc = function_root
            .clone()
            .or_else(|| self.program_root.clone())
            .unwrap_or_else(|| Rc::new(current_root.clone()));
        let function = find_function(&root_rc, &name)
            .ok_or_else(|| VmError::UnknownFunction(name.clone()))?;
        let (locals, frame_cells) = self.prepare_call_state(function, args, kwargs, env.as_ref())?;
        Ok(Value::Coroutine(Rc::new(RefCell::new(VmCoroutine {
            name,
            bytecode: Rc::new(function.clone()),
            root: root_rc,
            module_env,
            env,
            locals,
            frame_cells,
            stack: Vec::new(),
            pc: 0,
            handlers: Vec::new(),
            completed: false,
            result: None,
            suspended: false,
            waiting_on: None,
        }))))
    }

    /// Python `_resume_coroutine`: run the coroutine's saved frame until it
    /// suspends (`Ok(None)` with `suspended` set) or completes.
    fn resume_coroutine(&mut self, coro: &CoroutineRef) -> Result<Option<Value>, VmError> {
        if coro.borrow().completed {
            return Ok(coro
                .borrow()
                .result
                .clone()
                .unwrap_or(Ok(Value::Null))
                .ok());
        }
        let (bytecode, root, module_env, env, locals, frame_cells, stack, pc, handlers) = {
            let mut state = coro.borrow_mut();
            state.suspended = false;
            (
                state.bytecode.clone(),
                state.root.clone(),
                state.module_env.clone(),
                state.env.clone(),
                std::mem::take(&mut state.locals),
                std::mem::take(&mut state.frame_cells),
                std::mem::take(&mut state.stack),
                state.pc,
                std::mem::take(&mut state.handlers),
            )
        };
        let result = self.execute_bytecode(
            &bytecode,
            &root,
            locals,
            false,
            module_env,
            env,
            frame_cells,
            Some(Rc::clone(coro)),
            Some(ResumeState {
                stack,
                pc,
                handlers,
            }),
        );
        match result {
            Ok(value) => {
                // A suspend leaves the state saved inside the coroutine with
                // `suspended` set; the Ok(None) return value is not a result.
                if coro.borrow().suspended {
                    return Ok(None);
                }
                let mut state = coro.borrow_mut();
                state.completed = true;
                state.result = Some(Ok(value.clone().unwrap_or(Value::Null)));
                Ok(value)
            }
            Err(error) => {
                if matches!(error, VmError::GreenThreadPark(_)) {
                    // Suspension state was already saved by the trap — this
                    // is scheduler control flow, not a completion.
                    return Err(error);
                }
                // Python `_resume_coroutine` re-raises with the call stack
                // attached (`_attach_stack_trace`); at the coroutine boundary
                // `inspect_stack()` yields no frames, so the text is the
                // error followed by the bare trace header.
                let message = error.to_string();
                let wrapped = if message.contains("वाक् आवाहन-पथ (Vak Stack Trace):") {
                    message
                } else {
                    format!("{message}\nवाक् आवाहन-पथ (Vak Stack Trace):")
                };
                let mut state = coro.borrow_mut();
                state.completed = true;
                state.suspended = false;
                state.result = Some(Err(wrapped));
                Err(error)
            }
        }
    }

    /// Python `EventLoop.create_task`: register a coroutine, reusing an
    /// existing live task for the same coroutine.
    fn event_loop_create_task(&mut self, coro: CoroutineRef, name: &str) {
        if self
            .event_loop
            .tasks
            .iter()
            .any(|task| Rc::ptr_eq(&task.coro, &coro))
        {
            return;
        }
        let task_name = if name.is_empty() {
            format!("task-{}", self.event_loop.task_counter)
        } else {
            name.to_string()
        };
        self.event_loop.task_counter += 1;
        self.event_loop.tasks.push(EventLoopTask {
            name: task_name,
            coro,
        });
    }

    /// Python `EventLoop.run_until_complete`: run the loop until every task
    /// finishes, then return the main coroutine's result (or raise its
    /// exception).
    fn run_event_loop_until_complete(
        &mut self,
        main: CoroutineRef,
        root: &BytecodeAbi,
    ) -> Result<Value, VmError> {
        self.event_loop_create_task(Rc::clone(&main), "main");
        loop {
            let active: Vec<CoroutineRef> = self
                .event_loop
                .tasks
                .iter()
                .map(|task| Rc::clone(&task.coro))
                .filter(|coro| !coro.borrow().completed)
                .collect();
            if active.is_empty() {
                break;
            }
            self.event_loop_run_once(root)?;
        }
        match main.borrow().result.clone() {
            Some(Ok(value)) => Ok(value),
            // Python re-raises the stored exception object; the Display text
            // is what the awaiting trap surfaces to Vak handlers.
            Some(Err(text)) => Err(VmError::Raised(text)),
            None => Ok(Value::Null),
        }
    }

    /// Python `EventLoop._run_once`: timers, sleeping tasks, waiting tasks,
    /// then one round-robin pass over the runnable tasks.
    fn event_loop_run_once(&mut self, root: &BytecodeAbi) -> Result<(), VmError> {
        self.event_loop_process_timers(root)?;
        self.event_loop_process_sleeping_tasks();
        self.event_loop_process_waiting_tasks();

        let active: Vec<CoroutineRef> = self
            .event_loop
            .tasks
            .iter()
            .map(|task| Rc::clone(&task.coro))
            .filter(|coro| {
                let state = coro.borrow();
                !state.completed && !state.suspended
            })
            .collect();

        if active.is_empty() {
            let has_timers = self
                .event_loop
                .timers
                .iter()
                .any(|timer| !timer.borrow().cancelled);
            if !self.event_loop.sleeping.is_empty() || has_timers {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            return Ok(());
        }

        for coro in active {
            match self.resume_coroutine(&coro) {
                Ok(_) => {}
                // Task exceptions were recorded on the coroutine by
                // `resume_coroutine`; Python's loop keeps running the other
                // tasks (the main task's error surfaces at the end).
                Err(_) => {}
            }
        }
        Ok(())
    }

    /// Python `EventLoop._process_timers`: fire due timers. Timer callbacks
    /// run outside any coroutine; a callback that returns a coroutine
    /// schedules it as a new task (`_fire_timer_callback`).
    fn event_loop_process_timers(&mut self, root: &BytecodeAbi) -> Result<(), VmError> {
        let now = unix_now();
        let due: Vec<TimerRef> = self
            .event_loop
            .timers
            .iter()
            .filter(|timer| {
                let timer = timer.borrow();
                !timer.cancelled && now >= timer.next_fire
            })
            .cloned()
            .collect();
        for timer in due {
            let (callback, repeat, delay) = {
                let entry = timer.borrow();
                (entry.callback.clone(), entry.repeat, entry.delay)
            };
            if repeat {
                timer.borrow_mut().next_fire = unix_now() + delay;
            } else {
                // One-shot timers drop out after firing.
                timer.borrow_mut().cancelled = true;
                self.event_loop.timers.retain(|t| !Rc::ptr_eq(t, &timer));
            }
            let result = self.call_value(callback, Vec::new(), BTreeMap::new(), root, false);
            match result {
                Ok(Value::Coroutine(coro)) => {
                    self.event_loop_create_task(coro, "");
                }
                Ok(_) => {}
                // Python: a timer callback exception propagates out of
                // `_run_once` and aborts `run_until_complete`.
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Python `EventLoop._process_sleeping_tasks`: wake due sleepers by
    /// pushing the await result (`None`) onto their frame stack. Sleep waits
    /// are tracked exclusively through the `sleeping` list — Python clears
    /// `waiting_on` when it equals the request, which the native model
    /// represents by simply not routing sleep waits through `waiting_on`.
    fn event_loop_process_sleeping_tasks(&mut self) {
        let now = unix_now();
        let mut remaining = Vec::new();
        for (wake_time, coro, request) in std::mem::take(&mut self.event_loop.sleeping) {
            if now >= wake_time {
                request.borrow_mut().ready = true;
                let mut state = coro.borrow_mut();
                state.stack.push(Value::Null);
                state.suspended = false;
            } else {
                remaining.push((wake_time, coro, request));
            }
        }
        self.event_loop.sleeping = remaining;
    }

    /// Python `EventLoop._process_waiting_tasks`: resume tasks whose nested
    /// coroutine finished. An errored dependency completes the waiter with
    /// the same exception (Python stores the exception as the result).
    fn event_loop_process_waiting_tasks(&mut self) {
        let tasks: Vec<CoroutineRef> = self
            .event_loop
            .tasks
            .iter()
            .map(|task| Rc::clone(&task.coro))
            .collect();
        for coro in tasks {
            let waiting = {
                let state = coro.borrow();
                if state.completed || !state.suspended {
                    None
                } else {
                    state.waiting_on.clone()
                }
            };
            let Some(waiting) = waiting else { continue };
            let (waiting_completed, waiting_result) = {
                let waiting_state = waiting.borrow();
                (waiting_state.completed, waiting_state.result.clone())
            };
            if !waiting_completed {
                continue;
            }
            let mut state = coro.borrow_mut();
            state.waiting_on = None;
            match waiting_result {
                Some(Err(error)) => {
                    state.completed = true;
                    state.result = Some(Err(error));
                }
                Some(Ok(value)) => {
                    state.stack.push(value);
                    state.suspended = false;
                }
                None => {
                    state.stack.push(Value::Null);
                    state.suspended = false;
                }
            }
        }
    }

    /// Python `_start_thread` for `धागा_शुरू`: run the thread body on the
    /// shared VM (cooperative green thread — see `GreenThread`). The body is
    /// materialized as a resumable coroutine and runs immediately at spawn
    /// until it finishes or parks on `निद्रा`, mirroring `t.start()` handing
    /// the thread the GIL right away.
    fn start_green_thread(&mut self, func: Value, args_list: Vec<Value>) -> Result<Value, VmError> {
        self.thread_counter += 1;
        let coro = self.materialize_thread_coroutine(func, args_list)?;
        let index = self.green_threads.len();
        self.green_threads.push(GreenThread {
            coro,
            parked: None,
            finished: false,
        });
        let _ = self.run_one_green_thread(index)?;
        // Python returns the live threading.Thread; its str() embeds a
        // process-nondeterministic thread id, so any program printing it is
        // already non-deterministic on the reference VM. Keep the stable
        // prefix of Python's `<Thread(Thread-N (thread_main), started …)>`.
        Ok(Value::Str(format!(
            "<Thread(Thread-{} (thread_main), started)>",
            self.thread_counter
        )))
    }

    /// Python `thread_main`: "To run VakyaLang function in a thread, we need
    /// a new VM state" — a fresh frame with direct positional slot fill (no
    /// defaults, no closure/module env) on the shared globals. The native
    /// model stores the frame as a resumable coroutine instead.
    fn materialize_thread_coroutine(
        &mut self,
        func: Value,
        args_list: Vec<Value>,
    ) -> Result<CoroutineRef, VmError> {
        let Value::FunctionRef {
            name,
            root: function_root,
            ..
        } = &func
        else {
            return Err(VmError::NotCallable(func.type_name()));
        };
        let root_rc = function_root
            .clone()
            .or_else(|| self.program_root.clone())
            .ok_or(VmError::ProjectRootNotFound)?;
        let function = find_function(&root_rc, name)
            .ok_or_else(|| VmError::UnknownFunction(name.clone()))?
            .clone();
        let mut locals = vec![Value::Unset; function.var_names.len()];
        for (index, value) in args_list.into_iter().enumerate() {
            if index < locals.len() {
                locals[index] = value;
            }
        }
        Ok(Rc::new(RefCell::new(VmCoroutine {
            name: name.clone(),
            bytecode: Rc::new(function),
            root: root_rc,
            module_env: None,
            env: None,
            locals,
            frame_cells: BTreeMap::new(),
            stack: Vec::new(),
            pc: 0,
            handlers: Vec::new(),
            completed: false,
            result: None,
            suspended: false,
            waiting_on: None,
        })))
    }

    /// Run one green thread (by index) until it finishes, parks on sleep, or
    /// blocks on an await. Returns `true` when the thread reached completion.
    fn run_one_green_thread(&mut self, index: usize) -> Result<bool, VmError> {
        if self.green_threads[index].finished {
            return Ok(true);
        }
        if self.green_threads[index].parked.is_some() {
            return Ok(false);
        }
        let coro = Rc::clone(&self.green_threads[index].coro);
        let previous = self.active_green_thread.replace(index);
        let result = self.resume_coroutine(&coro);
        self.active_green_thread = previous;
        match result {
            Ok(_) => {
                if coro.borrow().suspended {
                    // The body awaited (AWAIT suspend): it now lives on the
                    // event loop and resumes when the loop next runs.
                    Ok(false)
                } else {
                    self.green_threads[index].finished = true;
                    Ok(true)
                }
            }
            Err(VmError::GreenThreadPark(_)) => {
                // The body hit `निद्रा`; the Sleep builtin already recorded
                // the wake time on the thread entry.
                Ok(false)
            }
            Err(error) => {
                // Python thread_main: `except Exception as e:
                // print(f"Thread Error: {e}")` — the error is reported, not
                // raised, and the thread is done.
                self.output.push_str(&format!("Thread Error: {error}\n"));
                self.green_threads[index].finished = true;
                Ok(true)
            }
        }
    }

    /// Python joins non-daemon threads when the interpreter exits: advance
    /// the green-thread clock to each parked thread's wake time (in wake
    /// order) and run it until every thread finishes. Threads blocked on an
    /// await are driven through the event loop (Python threads run their own
    /// nested `run_until_complete`).
    fn join_green_threads(&mut self, root: &BytecodeAbi) -> Result<(), VmError> {
        loop {
            // Wake the earliest parked thread.
            let next_parked = self
                .green_threads
                .iter()
                .enumerate()
                .filter(|(_, thread)| !thread.finished && thread.parked.is_some())
                .min_by_key(|(_, thread)| thread.parked.unwrap_or(f64::INFINITY).to_bits())
                .map(|(index, _)| index);
            if let Some(index) = next_parked {
                let wake = self.green_threads[index].parked.unwrap_or(self.green_clock);
                if wake > self.green_clock {
                    self.green_clock = wake;
                }
                self.green_threads[index].parked = None;
                let _ = self.run_one_green_thread(index)?;
                continue;
            }
            // Drive any thread blocked on an await through the event loop.
            let awaiting = self
                .green_threads
                .iter()
                .enumerate()
                .find(|(_, thread)| {
                    !thread.finished && thread.parked.is_none() && thread.coro.borrow().suspended
                })
                .map(|(index, _)| index);
            if let Some(index) = awaiting {
                let coro = Rc::clone(&self.green_threads[index].coro);
                let result = self.run_event_loop_until_complete(coro, root);
                // Whatever the outcome, sync the thread bookkeeping.
                for entry in &mut self.green_threads {
                    if entry.finished {
                        continue;
                    }
                    let state = entry.coro.borrow();
                    if state.completed {
                        entry.finished = true;
                    }
                }
                if let Err(error) = result {
                    // Mirrors thread_main's catch-all: report, don't raise.
                    self.output.push_str(&format!("Thread Error: {error}\n"));
                    self.green_threads[index].finished = true;
                }
                continue;
            }
            break;
        }
        Ok(())
    }

    /// Main-thread blocking `निद्रा`: advance the green-thread clock to the
    /// target instant, waking parked threads (in wake order) as their wake
    /// time passes — the cooperative mirror of Python's concurrently
    /// sleeping OS threads.
    fn green_sleep_main(&mut self, seconds: f64) {
        let end = self.green_clock + seconds.max(0.0);
        loop {
            let next = self
                .green_threads
                .iter()
                .enumerate()
                .filter(|(_, thread)| !thread.finished && thread.parked.is_some())
                .filter(|(_, thread)| thread.parked.unwrap_or(f64::INFINITY) <= end)
                .min_by_key(|(_, thread)| thread.parked.unwrap_or(f64::INFINITY).to_bits())
                .map(|(index, _)| index);
            let Some(index) = next else { break };
            self.green_clock = self.green_threads[index].parked.unwrap_or(end);
            self.green_threads[index].parked = None;
            let _ = self.run_one_green_thread(index);
        }
        self.green_clock = end;
    }

    fn call_value(
        &mut self,
        callee: Value,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
        root: &BytecodeAbi,
        // Whether the calling instruction belongs to a green thread's top
        // frame — the Sleep builtin parks the thread only for those calls.
        in_thread_top: bool,
    ) -> Result<Value, VmError> {
        match callee {
            Value::FunctionRef {
                name,
                is_async,
                root: function_root,
                module_env,
                env,
            } => {
                // Python `_materialize_callable`: an async function call
                // produces a VakCoroutine object without executing it. The
                // coroutine only runs when awaited (or scheduled by a timer).
                if is_async {
                    return self.materialize_coroutine(
                        name,
                        function_root,
                        module_env,
                        env,
                        args,
                        kwargs,
                        root,
                    );
                }
                let function_root_ref = function_root.as_deref().unwrap_or(root);
                if let Some(function) = find_function(function_root_ref, &name) {
                    return self.invoke_function_ref(
                        function,
                        function_root_ref,
                        module_env,
                        env.clone(),
                        args,
                        kwargs,
                    );
                }
                // Python resolution order (`_resolve_function_bytecode`):
                // current frame's bytecode, then the root program bytecode
                // (`frames[0]`). A program-defined function passed into an
                // imported module (e.g. a callback handed to `event_loop`)
                // carries no defining root, so the module's call site falls
                // back to the VM's stored program ABI. The Rc handle is kept
                // in a local so the found reference never borrows `self`.
                let program_root = self.program_root.clone();
                let function = program_root
                    .as_deref()
                    .and_then(|program| find_function(program, &name))
                    .ok_or_else(|| VmError::UnknownFunction(name.clone()))?;
                self.invoke_function_ref(
                    function,
                    function_root_ref,
                    module_env,
                    env,
                    args,
                    kwargs,
                )
            }
            Value::Class(class) => self.instantiate_class(class, args, kwargs, root),
            Value::BoundMethod { object, method_name } => {
                self.call_method_named(*object, &method_name, args, kwargs, root)
            }
            Value::Builtin(builtin) => {
                self.call_builtin(builtin, args, kwargs, root, in_thread_top)
                    .map_err(VmError::into_builtin_call_error)
            }
            // Wrapped Python callables/modules from the पायथन_* bridge. A
            // direct call takes Python's `callable(func)` branch, so its
            // errors carry the same "Error calling builtin: …" wrap.
            Value::PyObject(handle) => handle
                .call(args, kwargs)
                .map_err(VmError::into_builtin_call_error),
            other => Err(VmError::NotCallable(other.type_name())),
        }
    }

    fn bind_call_arguments_with_receiver(
        &mut self,
        bytecode: &BytecodeAbi,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
        receiver: Option<Value>,
    ) -> Result<Vec<Value>, VmError> {
        let num_params = bytecode.num_params as usize;
        let mut locals = vec![Value::Unset; bytecode.var_names.len()];
        let self_offset = usize::from(receiver.is_some());
        if let Some(receiver_value) = receiver {
            if !locals.is_empty() {
                locals[0] = receiver_value;
            }
        }

        let param_names = if bytecode.param_names.len() >= num_params {
            bytecode.param_names[self_offset..num_params].to_vec()
        } else {
            bytecode
                .var_names
                .iter()
                .skip(self_offset)
                .take(num_params.saturating_sub(self_offset))
                .cloned()
                .collect()
        };

        let user_param_count = num_params.saturating_sub(self_offset);
        let mut assigned = vec![false; user_param_count];
        let positional_to_assign = args.len().min(user_param_count);
        for (index, arg) in args.iter().take(positional_to_assign).cloned().enumerate() {
            locals[self_offset + index] = arg;
            assigned[index] = true;
        }

        if args.len() > user_param_count && bytecode.varargs_name.is_none() {
            return Err(VmError::TooManyPositionalArguments(bytecode.name.clone()));
        }

        for (name, value) in kwargs {
            let Some(param_index) = param_names.iter().position(|param| param == &name) else {
                return Err(VmError::UnexpectedKeywordArgument(name));
            };
            if assigned[param_index] {
                return Err(VmError::MultipleValuesForArgument(name));
            }
            locals[self_offset + param_index] = value;
            assigned[param_index] = true;
        }

        let mut defaults = bytecode
            .defaults
            .iter()
            .enumerate()
            .map(|(default_index, default_value)| {
                Self::cached_abi_value(
                    &bytecode.defaults_values,
                    default_index,
                    default_value,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        if defaults.len() < num_params {
            let mut padded = vec![Value::MissingDefault; num_params - defaults.len()];
            padded.extend(defaults);
            defaults = padded;
        } else if defaults.len() > num_params {
            defaults.truncate(num_params);
        }

        for index in 0..user_param_count {
            if assigned[index] {
                continue;
            }
            let local_index = self_offset + index;
            let default_value = defaults
                .get(local_index)
                .cloned()
                .unwrap_or(Value::MissingDefault);
            if !matches!(default_value, Value::MissingDefault) {
                locals[local_index] = default_value;
            } else {
                let name = param_names
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| format!("arg{index}"));
                return Err(VmError::MissingRequiredArgument(name));
            }
        }

        if bytecode.varargs_name.is_some() {
            let extras = args.into_iter().skip(user_param_count).collect::<Vec<_>>();
            if num_params < locals.len() {
                locals[num_params] = Value::List(Rc::new(RefCell::new(extras)));
            }
        }

        Ok(locals)
    }

    fn instantiate_class(
        &mut self,
        class: Rc<VakClass>,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
        fallback_root: &BytecodeAbi,
    ) -> Result<Value, VmError> {
        let instance = Rc::new(RefCell::new(VakInstance {
            klass: class.clone(),
            attrs: BTreeMap::new(),
        }));
        let instance_value = Value::Instance(instance.clone());

        if let Some(constructor_name) = self.constructor_name(&class) {
            let constructor = class
                .methods
                .get(constructor_name)
                .ok_or_else(|| VmError::UnknownFunction(constructor_name.to_string()))?;
            let constructor_root = class.root.as_deref().unwrap_or(fallback_root);
            let locals = self.bind_call_arguments_with_receiver(
                constructor,
                args,
                kwargs,
                Some(instance_value.clone()),
            )?;
            let _ = self.execute_bytecode(
                constructor,
                constructor_root,
                locals,
                false,
                class.module_env.clone(),
                None,
                BTreeMap::new(),
                None,
                None,
            )?;
        } else if !args.is_empty() || !kwargs.is_empty() {
            return Err(VmError::TooManyPositionalArguments(class.name.clone()));
        }

        Ok(instance_value)
    }

    fn constructor_name<'a>(&self, class: &'a VakClass) -> Option<&'a str> {
        if class.methods.contains_key("प्रारम्भ") {
            Some("प्रारम्भ")
        } else if class.methods.contains_key("__init__") {
            Some("__init__")
        } else {
            None
        }
    }

    fn call_method_named(
        &mut self,
        object: Value,
        method_name: &str,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
        fallback_root: &BytecodeAbi,
    ) -> Result<Value, VmError> {
        match object {
            Value::Instance(instance) => {
                let class = instance.borrow().klass.clone();
                if let Some(method) = class.methods.get(method_name) {
                    let method_root = class.root.as_deref().unwrap_or(fallback_root);
                    let locals = self.bind_call_arguments_with_receiver(
                        method,
                        args,
                        kwargs,
                        Some(Value::Instance(instance.clone())),
                    )?;
                    Ok(self
                        .execute_bytecode(
                            method,
                            method_root,
                            locals,
                            false,
                            class.module_env.clone(),
                            None,
                            BTreeMap::new(),
                            None,
                            None,
                        )?
                        .unwrap_or(Value::Null))
                } else if method_name == "__enter__" {
                    Ok(Value::Instance(instance))
                } else {
                    Err(VmError::AttributeNotFound {
                        target: class.name.clone(),
                        attribute: method_name.to_string(),
                    })
                }
            }
            Value::Module(module) => {
                let value = module.attrs.get(method_name).cloned().ok_or_else(|| VmError::AttributeNotFound {
                    target: format!("module {}", module.name),
                    attribute: method_name.to_string(),
                })?;
                self.call_value(value, args, kwargs, module.root.as_ref(), false)
            }
            // CALL_METHOD on a py_bridge wrapper mirrors Python's generic
            // branch: `hasattr(obj, name)` then `getattr(obj, name)(...)`.
            // hasattr swallows raw AttributeErrors (private names → the
            // "Object <wrapper> has no method …" VMError) while py_bridge
            // exceptions propagate with their own message.
            Value::PyObject(handle) => {
                let attribute = match handle.get_attr(method_name) {
                    Ok(value) => value,
                    Err(VmError::PyObjectAttributeError(_)) => {
                        let wrapper_class = match handle.kind {
                            PyWrapperKind::Object => "PythonObjectWrapper",
                            PyWrapperKind::Callable => "WrappedCallable",
                            PyWrapperKind::Class => "PythonClassWrapper",
                        };
                        return Err(VmError::PythonBridge(format!(
                            "Object {wrapper_class} has no method {method_name}"
                        )));
                    }
                    Err(other) => return Err(other),
                };
                self.call_value(attribute, args, kwargs, fallback_root, false)
            }
            Value::List(items) => self.call_list_method(items, method_name, args, kwargs),
            Value::Dict(items) => self.call_dict_method(items, method_name, args, kwargs),
            Value::Str(text) => self.call_string_method(text, method_name, args, kwargs),
            other => Err(VmError::AttributeNotFound {
                target: other.type_name().to_string(),
                attribute: method_name.to_string(),
            }),
        }
    }

    fn call_list_method(
        &mut self,
        items: Rc<RefCell<Vec<Value>>>,
        method_name: &str,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
    ) -> Result<Value, VmError> {
        reject_kwargs(method_name, &kwargs)?;
        match method_name {
            "append" | "जोड़ो" => {
                if let Some(value) = args.first() {
                    items.borrow_mut().push(value.clone());
                }
                Ok(Value::Null)
            }
            "pop" | "निकालो" | "हटाओ" => {
                // Python list.pop(index): optional index, negative counts from
                // the end, empty list raises IndexError.
                let mut items_ref = items.borrow_mut();
                match args.first() {
                    Some(index) => {
                        let raw = index.to_i64()?;
                        let len = items_ref.len() as i64;
                        let position = if raw < 0 { len + raw } else { raw };
                        if position < 0 || position >= len {
                            return Err(VmError::IndexOutOfRange);
                        }
                        Ok(items_ref.remove(position as usize))
                    }
                    None => items_ref
                        .pop()
                        .ok_or(VmError::IndexOutOfRange),
                }
            }
            "clear" | "स्वच्छ" => {
                items.borrow_mut().clear();
                Ok(Value::Null)
            }
            "extend" | "विस्तार" => {
                if let Some(value) = args.first() {
                    items.borrow_mut().extend(value.iter_items()?);
                }
                Ok(Value::Null)
            }
            "count" | "गणना" => {
                let needle = args.first().cloned().unwrap_or(Value::Null);
                let count = items.borrow().iter().filter(|item| item.cmp_eq(&needle)).count();
                Ok(Value::Int(count as i64))
            }
            "index" | "अनुक्रमणिका" => {
                let needle = args.first().cloned().unwrap_or(Value::Null);
                let position = items
                    .borrow()
                    .iter()
                    .position(|item| item.cmp_eq(&needle))
                    .ok_or(VmError::IndexOutOfRange)?;
                Ok(Value::Int(position as i64))
            }
            "reverse" | "विपरीत" => {
                items.borrow_mut().reverse();
                Ok(Value::Null)
            }
            "sort" | "क्रमबद्ध" => {
                // Python list.sort() orders numerically for numbers and
                // lexicographically for strings — not by stringified form.
                items.borrow_mut().sort_by(|left, right| {
                    match value_total_cmp(left, right) {
                        Ok(ordering) => ordering,
                        Err(_) => left
                            .stringify()
                            .cmp(&right.stringify()),
                    }
                });
                Ok(Value::Null)
            }
            _ => Err(VmError::AttributeNotFound {
                target: "list".to_string(),
                attribute: method_name.to_string(),
            }),
        }
    }

    fn call_dict_method(
        &mut self,
        items: Rc<RefCell<Vec<(Value, Value)>>>,
        method_name: &str,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
    ) -> Result<Value, VmError> {
        reject_kwargs(method_name, &kwargs)?;
        match method_name {
            "keys" | "कुंजियाँ" => Ok(Value::List(Rc::new(RefCell::new(
                items.borrow().iter().map(|(key, _)| key.clone()).collect(),
            )))),
            "values" | "मान" => Ok(Value::List(Rc::new(RefCell::new(
                items.borrow().iter().map(|(_, value)| value.clone()).collect(),
            )))),
            "get" => {
                let key = args.first().cloned().unwrap_or(Value::Null);
                let default = args.get(1).cloned().unwrap_or(Value::Null);
                for (existing_key, existing_value) in items.borrow().iter() {
                    if existing_key.cmp_eq(&key) {
                        return Ok(existing_value.clone());
                    }
                }
                Ok(default)
            }
            _ => Err(VmError::AttributeNotFound {
                target: "dict".to_string(),
                attribute: method_name.to_string(),
            }),
        }
    }

    fn call_string_method(
        &mut self,
        text: String,
        method_name: &str,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
    ) -> Result<Value, VmError> {
        reject_kwargs(method_name, &kwargs)?;
        match method_name {
            "upper" | "उच्च" => Ok(Value::Str(text.to_uppercase())),
            "lower" | "निम्न" => Ok(Value::Str(text.to_lowercase())),
            "strip" | "छाँटो" => Ok(Value::Str(text.trim().to_string())),
            "split" | "विभाजन" => {
                let separator = args
                    .first()
                    .cloned()
                    .unwrap_or_else(|| Value::Str(" ".to_string()))
                    .stringify();
                let pieces = if separator.is_empty() {
                    text.chars().map(|ch| Value::Str(ch.to_string())).collect()
                } else {
                    text.split(&separator)
                        .map(|part| Value::Str(part.to_string()))
                        .collect()
                };
                Ok(Value::List(Rc::new(RefCell::new(pieces))))
            }
            _ => Err(VmError::AttributeNotFound {
                target: "str".to_string(),
                attribute: method_name.to_string(),
            }),
        }
    }

    fn import_module(
        &mut self,
        module_name: &str,
        current_bytecode: &BytecodeAbi,
    ) -> Result<Rc<VakModule>, VmError> {
        let (resolved_name, module_path) = self.resolve_module_path(module_name, current_bytecode)?;
        let cache_key = fs::canonicalize(&module_path)
            .unwrap_or_else(|_| module_path.clone())
            .to_string_lossy()
            .to_string();
        if let Some(module) = self.module_cache.get(&cache_key) {
            return Ok(module.clone());
        }

        let envelope = self.load_module_abi(&module_path)?;
        let module_root = Rc::new(envelope.bytecode.clone());
        let mut child_vm = Vm::new();
        child_vm.module_cache = self.module_cache.clone();
        let _ = child_vm.run(Rc::clone(&module_root))?;
        // Python runs imported modules with `module_vm.suppress_output = True`
        // (import-time prints never reach the host program's stdout), so the
        // native VM drops the child output here as well.
        self.module_cache.extend(child_vm.module_cache.clone());

        // Python keeps the module's live namespace reachable from every
        // exported function (module_env), so sibling functions and module
        // constants resolve inside function bodies. The env map itself must
        // be adopted too (self-referential, like Python's module_env tuples).
        let raw_globals = std::mem::take(&mut child_vm.globals);
        let module_env: ModuleEnv = Rc::new(RefCell::new(BTreeMap::new()));
        for (name, value) in raw_globals {
            let adopted = adopt_module_value(value, module_root.clone(), &module_env);
            module_env.borrow_mut().insert(name, adopted);
        }
        let mut attrs = BTreeMap::new();
        for (name, value) in module_env.borrow().iter() {
            if is_internal_binding_name(name) {
                continue;
            }
            attrs.insert(name.clone(), value.clone());
        }

        let module = Rc::new(VakModule {
            name: resolved_name,
            attrs,
            root: module_root,
        });
        self.module_cache.insert(cache_key, module.clone());
        Ok(module)
    }

    fn resolve_module_path(
        &self,
        module_name: &str,
        current_bytecode: &BytecodeAbi,
    ) -> Result<(String, PathBuf), VmError> {
        for candidate_name in module_name_candidates(module_name) {
            let mut relative_names = vec![candidate_name.clone()];
            let package_name = candidate_name.replace('.', std::path::MAIN_SEPARATOR_STR);
            if package_name != candidate_name {
                relative_names.push(package_name);
            }

            for search_dir in module_search_dirs(current_bytecode) {
                for relative_name in &relative_names {
                    let file_path = search_dir.join(format!("{relative_name}.vak"));
                    if file_path.exists() {
                        return Ok((candidate_name.clone(), file_path));
                    }

                    let init_path = search_dir.join(relative_name).join("__init__.vak");
                    if init_path.exists() {
                        return Ok((candidate_name.clone(), init_path));
                    }
                }
            }
        }

        Err(VmError::ModuleNotFound(module_name.to_string()))
    }

    fn load_module_abi(&self, module_path: &Path) -> Result<AbiEnvelope, VmError> {
        let abi_path = module_path.with_extension("abi.json");
        if abi_path.exists() {
            return AbiEnvelope::from_path(&abi_path)
                .map_err(|error| VmError::ImportBridgeFailed(error.to_string()));
        }

        // B10: embedded stdlib fallback — the build machine commits the 60
        // stdlib ABI envelopes (scripts/export_stdlib_abi.py) and this binary
        // carries them, so a Python-free target machine still resolves आयात.
        if let Some(module_name) = module_path.file_stem().and_then(|stem| stem.to_str()) {
            if let Some(embedded) = crate::embedded_stdlib::embedded_module(module_name) {
                return AbiEnvelope::parse_str(embedded)
                    .map_err(|error| VmError::ImportBridgeFailed(error.to_string()));
            }
        }

        let project_root = find_project_root().ok_or(VmError::ProjectRootNotFound)?;
        let export_script = project_root.join("runtime").join("export_abi.py");
        let temp_abi = env::temp_dir().join(format!(
            "vak_import_{}_{}.abi.json",
            std::process::id(),
            module_path
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("module")
        ));

        let python_commands = python_command_candidates();
        for (program, prefix_args) in python_commands {
            let mut command = Command::new(&program);
            for arg in &prefix_args {
                command.arg(arg);
            }
            command.arg(&export_script).arg(module_path).arg("-o").arg(&temp_abi);
            command.current_dir(&project_root);
            let output = command.output();
            if let Ok(output) = output {
                if output.status.success() {
                    let envelope = AbiEnvelope::from_path(&temp_abi)
                        .map_err(|error| VmError::ImportBridgeFailed(error.to_string()))?;
                    let _ = fs::remove_file(&temp_abi);
                    return Ok(envelope);
                }
            }
        }

        Err(VmError::PythonNotFound)
    }

    /// Lazily spawn the persistent Python interpreter backing the पायथन_*
    /// bridge (the reference VM imports py_bridge in-process; the native VM
    /// pays one child process per VM run, created on first use).
    fn ensure_py_session(&mut self) -> Result<Rc<RefCell<PySession>>, VmError> {
        if let Some(session) = &self.py_session {
            return Ok(Rc::clone(session));
        }
        let session = PySession::spawn()?;
        self.py_session = Some(Rc::clone(&session));
        Ok(session)
    }

    fn call_builtin(
        &mut self,
        builtin: Builtin,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
        root: &BytecodeAbi,
        // Whether the calling instruction belongs to a green thread's top
        // frame (drives the Sleep park/block decision).
        in_thread_top: bool,
    ) -> Result<Value, VmError> {
        use Builtin::*;
        if matches!(
            builtin,
            ChitraCanvas
                | ChitraFill
                | ChitraPoint
                | ChitraLine
                | ChitraCircle
                | ChitraRect
                | ChitraPolygon
                | ChitraText
                | ChitraSave
                | ChitraLoad
                | ChitraColor
                | ChitraColors
                | ChitraWidth
                | ChitraHeight
                | ChitraPixelGet
                | ChitraPixelSet
                | ChitraClear
                | ChitraTextCentered
                | ChitraGradient
                | ChitraRotate
                | ChitraMandala
                | ChitraKaleidoscope
        ) {
            return self.call_chitra_builtin(builtin, args, kwargs);
        }
        match builtin {
            Builtin::ChitraCanvas
            | Builtin::ChitraFill
            | Builtin::ChitraPoint
            | Builtin::ChitraLine
            | Builtin::ChitraCircle
            | Builtin::ChitraRect
            | Builtin::ChitraPolygon
            | Builtin::ChitraText
            | Builtin::ChitraSave
            | Builtin::ChitraLoad
            | Builtin::ChitraColor
            | Builtin::ChitraColors
            | Builtin::ChitraWidth
            | Builtin::ChitraHeight
            | Builtin::ChitraPixelGet
            | Builtin::ChitraPixelSet
            | Builtin::ChitraClear
            | Builtin::ChitraTextCentered
            | Builtin::ChitraGradient
            | Builtin::ChitraRotate
            | Builtin::ChitraMandala
            | Builtin::ChitraKaleidoscope => {
                // Routed to the chitrakala helper above; kept here so the
                // match stays exhaustive over the Builtin enum.
                self.call_chitra_builtin(builtin, args, kwargs)
            }
            Builtin::VakStr => {
                reject_kwargs("str", &kwargs)?;
                Ok(Value::Str(
                    args.first().cloned().unwrap_or(Value::Null).stringify(),
                ))
            }
            Builtin::Range => {
                reject_kwargs("range", &kwargs)?;
                let (start, stop, step) = match args.as_slice() {
                    [stop] => (0, stop.to_i64()?, 1),
                    [start, stop] => (start.to_i64()?, stop.to_i64()?, 1),
                    [start, stop, step] => (start.to_i64()?, stop.to_i64()?, step.to_i64()?),
                    _ => return Err(VmError::UnsupportedBuiltin("range arity".to_string())),
                };
                if step == 0 {
                    return Err(VmError::DivisionByZero);
                }
                let mut values = Vec::new();
                if step > 0 {
                    let mut current = start;
                    while current < stop {
                        values.push(Value::Int(current));
                        current += step;
                    }
                } else {
                    let mut current = start;
                    while current > stop {
                        values.push(Value::Int(current));
                        current += step;
                    }
                }
                Ok(Value::List(Rc::new(RefCell::new(values))))
            }
            Builtin::Len => {
                reject_kwargs("len", &kwargs)?;
                let value = args
                    .first()
                    .ok_or_else(|| VmError::UnsupportedBuiltin("len arity".to_string()))?;
                let length = match value {
                    // ASCII fast path: chars().count() is O(n) per call; for
                    // ASCII, byte length == char count, and is_ascii() is a
                    // vectorized scan. Non-ASCII keeps the exact count.
                    Value::Str(text) => {
                        if text.is_ascii() {
                            text.len()
                        } else {
                            text.chars().count()
                        }
                    }
                    Value::List(items) => items.borrow().len(),
                    Value::Set(items) => items.borrow().len(),
                    Value::Tuple(items) => items.len(),
                    Value::Dict(items) => items.borrow().len(),
                    other => {
                        return Err(VmError::TypeMismatch {
                            expected: "sized value",
                            actual: other.type_name(),
                        })
                    }
                };
                Ok(Value::Int(length as i64))
            }
            Builtin::VakType => {
                reject_kwargs("type", &kwargs)?;
                Ok(Value::Str(args.first().cloned().unwrap_or(Value::Null).classify()))
            }
            Builtin::ToInt => {
                reject_kwargs("int", &kwargs)?;
                let value = args.first().cloned().unwrap_or(Value::Int(0));
                let converted = match value {
                    Value::Int(value) => value,
                    Value::Float(value) => value.trunc() as i64,
                    Value::Bool(value) => {
                        if value {
                            1
                        } else {
                            0
                        }
                    }
                    Value::Str(text) => parse_int_like(&text).map_err(|_| VmError::TypeMismatch {
                        expected: "int-compatible string",
                        actual: "str",
                    })?,
                    other => {
                        return Err(VmError::TypeMismatch {
                            expected: "int-compatible value",
                            actual: other.type_name(),
                        })
                    }
                };
                Ok(Value::Int(converted))
            }
            Builtin::ToFloat => {
                reject_kwargs("float", &kwargs)?;
                let value = args.first().cloned().unwrap_or(Value::Float(0.0));
                let converted = match value {
                    Value::Int(value) => value as f64,
                    Value::Float(value) => value,
                    Value::Bool(value) => {
                        if value {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    Value::Str(text) => parse_float_like(&text).map_err(|_| VmError::TypeMismatch {
                        expected: "float-compatible string",
                        actual: "str",
                    })?,
                    other => {
                        return Err(VmError::TypeMismatch {
                            expected: "float-compatible value",
                            actual: other.type_name(),
                        })
                    }
                };
                Ok(Value::Float(converted))
            }
            Builtin::Print => {
                let sep = kwargs
                    .get("sep")
                    .cloned()
                    .unwrap_or_else(|| Value::Str(" ".to_string()))
                    .stringify();
                let end = kwargs
                    .get("end")
                    .cloned()
                    .unwrap_or_else(|| Value::Str("\n".to_string()))
                    .stringify();
                let line = args
                    .iter()
                    .map(Value::stringify)
                    .collect::<Vec<_>>()
                    .join(&sep);
                self.output.push_str(&line);
                self.output.push_str(&end);
                Ok(Value::Null)
            }
            Builtin::Join => {
                reject_kwargs("संयोग", &kwargs)?;
                let Some(sequence) = args.first() else {
                    return Err(VmError::UnsupportedBuiltin("संयोग arity".to_string()));
                };
                let separator = args
                    .get(1)
                    .cloned()
                    .unwrap_or_else(|| Value::Str(String::new()))
                    .stringify();
                let joined = sequence
                    .iter_items()?
                    .iter()
                    .map(Value::stringify)
                    .collect::<Vec<_>>()
                    .join(&separator);
                Ok(Value::Str(joined))
            }
            Builtin::Split => {
                reject_kwargs("विभाजन", &kwargs)?;
                let text = args
                    .first()
                    .cloned()
                    .unwrap_or(Value::Str(String::new()))
                    .stringify();
                let separator = args
                    .get(1)
                    .cloned()
                    .unwrap_or_else(|| Value::Str(" ".to_string()))
                    .stringify();
                let parts = if separator.is_empty() {
                    text.chars()
                        .map(|ch| Value::Str(ch.to_string()))
                        .collect::<Vec<_>>()
                } else {
                    text.split(&separator)
                        .map(|part| Value::Str(part.to_string()))
                        .collect::<Vec<_>>()
                };
                Ok(Value::List(Rc::new(RefCell::new(parts))))
            }
            Builtin::Strip => {
                reject_kwargs("छाँटो", &kwargs)?;
                Ok(Value::Str(
                    args.first()
                        .cloned()
                        .unwrap_or(Value::Str(String::new()))
                        .stringify()
                        .trim()
                        .to_string(),
                ))
            }
            Builtin::Upper => {
                reject_kwargs("उच्च", &kwargs)?;
                Ok(Value::Str(
                    args.first()
                        .cloned()
                        .unwrap_or(Value::Str(String::new()))
                        .stringify()
                        .to_uppercase(),
                ))
            }
            Builtin::Lower => {
                reject_kwargs("निम्न", &kwargs)?;
                Ok(Value::Str(
                    args.first()
                        .cloned()
                        .unwrap_or(Value::Str(String::new()))
                        .stringify()
                        .to_lowercase(),
                ))
            }
            Builtin::Sorted => {
                reject_kwargs("क्रमबद्ध", &kwargs)?;
                let mut items = args
                    .first()
                    .ok_or_else(|| VmError::UnsupportedBuiltin("क्रमबद्ध arity".to_string()))?
                    .iter_items()?;
                items.sort_by_key(Value::stringify);
                Ok(Value::List(Rc::new(RefCell::new(items))))
            }
            Builtin::Sum => {
                reject_kwargs("योग", &kwargs)?;
                let items = args
                    .first()
                    .ok_or_else(|| VmError::UnsupportedBuiltin("योग arity".to_string()))?
                    .iter_items()?;
                let mut total = Value::Int(0);
                for item in items {
                    total = total.add(item)?;
                }
                Ok(total)
            }
            Builtin::Max => {
                reject_kwargs("अधिकतम", &kwargs)?;
                max_or_min(args, true)
            }
            Builtin::Min => {
                reject_kwargs("न्यूनतम", &kwargs)?;
                max_or_min(args, false)
            }
            Builtin::DictKeys => {
                reject_kwargs("कुंजियाँ", &kwargs)?;
                let Some(Value::Dict(items)) = args.first() else {
                    return Err(VmError::TypeMismatch {
                        expected: "dict",
                        actual: args.first().map(Value::type_name).unwrap_or("null"),
                    });
                };
                Ok(Value::List(Rc::new(RefCell::new(
                    items.borrow().iter().map(|(key, _)| key.clone()).collect(),
                ))))
            }
            Builtin::DictValues => {
                reject_kwargs("मान", &kwargs)?;
                let Some(Value::Dict(items)) = args.first() else {
                    return Err(VmError::TypeMismatch {
                        expected: "dict",
                        actual: args.first().map(Value::type_name).unwrap_or("null"),
                    });
                };
                Ok(Value::List(Rc::new(RefCell::new(
                    items.borrow().iter().map(|(_, value)| value.clone()).collect(),
                ))))
            }
            Builtin::Sqrt => {
                reject_kwargs("वर्गमूल", &kwargs)?;
                let input = args.first().cloned().unwrap_or(Value::Int(0)).to_f64()?;
                Ok(Value::Float(input.sqrt()))
            }
            Builtin::Abs => {
                reject_kwargs("परम", &kwargs)?;
                match args.first().cloned().unwrap_or(Value::Int(0)) {
                    Value::Int(value) => Ok(Value::Int(value.abs())),
                    Value::Float(value) => Ok(Value::Float(value.abs())),
                    other => Err(VmError::TypeMismatch {
                        expected: "numeric",
                        actual: other.type_name(),
                    }),
                }
            }
            Builtin::Round => {
                reject_kwargs("round", &kwargs)?;
                let input = args.first().cloned().unwrap_or(Value::Int(0)).to_f64()?;
                Ok(Value::Int(input.round() as i64))
            }
            Builtin::Ord => {
                reject_kwargs("ord", &kwargs)?;
                let text = args
                    .first()
                    .cloned()
                    .unwrap_or(Value::Str(String::new()))
                    .stringify();
                let Some(ch) = text.chars().next() else {
                    return Err(VmError::UnsupportedBuiltin("ord empty string".to_string()));
                };
                Ok(Value::Int(ch as i64))
            }
            Builtin::Chr => {
                reject_kwargs("chr", &kwargs)?;
                let value = args.first().cloned().unwrap_or(Value::Int(0)).to_i64()?;
                let Some(ch) = char::from_u32(value as u32) else {
                    return Err(VmError::UnsupportedBuiltin("chr range".to_string()));
                };
                Ok(Value::Str(ch.to_string()))
            }
            Builtin::Bool => {
                reject_kwargs("bool", &kwargs)?;
                Ok(Value::Bool(
                    args.first().cloned().unwrap_or(Value::Null).truthy(),
                ))
            }
            Builtin::List => {
                reject_kwargs("list", &kwargs)?;
                if let Some(value) = args.first() {
                    Ok(Value::List(Rc::new(RefCell::new(value.iter_items()?))))
                } else {
                    Ok(Value::List(Rc::new(RefCell::new(Vec::new()))))
                }
            }
            Builtin::Dict => {
                reject_kwargs("dict", &kwargs)?;
                if args.is_empty() {
                    return Ok(Value::Dict(Rc::new(RefCell::new(Vec::new()))));
                }
                let pairs_source = args[0].iter_items()?;
                let mut pairs = Vec::new();
                for item in pairs_source {
                    let Value::Tuple(values) = item else {
                        return Err(VmError::TypeMismatch {
                            expected: "sequence of key/value tuples",
                            actual: item.type_name(),
                        });
                    };
                    if values.len() != 2 {
                        return Err(VmError::TypeMismatch {
                            expected: "2-item tuple",
                            actual: "tuple",
                        });
                    }
                    pairs.push((values[0].clone(), values[1].clone()));
                }
                Ok(Value::Dict(Rc::new(RefCell::new(pairs))))
            }
            Builtin::Set => {
                reject_kwargs("set", &kwargs)?;
                if let Some(value) = args.first() {
                    let mut unique = Vec::new();
                    for item in value.iter_items()? {
                        if !unique.iter().any(|existing: &Value| existing.cmp_eq(&item)) {
                            unique.push(item);
                        }
                    }
                    Ok(Value::Set(Rc::new(RefCell::new(unique))))
                } else {
                    Ok(Value::Set(Rc::new(RefCell::new(Vec::new()))))
                }
            }
            Builtin::Callable => {
                reject_kwargs("callable", &kwargs)?;
                Ok(Value::Bool(matches!(
                    args.first(),
                    Some(Value::FunctionRef { .. })
                        | Some(Value::Builtin(_))
                        | Some(Value::Class(_))
                        | Some(Value::BoundMethod { .. })
                )))
            }
            Builtin::HasAttr => {
                reject_kwargs("hasattr", &kwargs)?;
                if args.len() != 2 {
                    return Err(VmError::UnsupportedBuiltin("hasattr arity".to_string()));
                }
                let attr_name = args[1].stringify();
                Ok(Value::Bool(value_has_attr(&args[0], &attr_name)))
            }
            Builtin::IsInstance => {
                reject_kwargs("isinstance", &kwargs)?;
                if args.len() != 2 {
                    return Err(VmError::UnsupportedBuiltin("isinstance arity".to_string()));
                }
                Ok(Value::Bool(value_is_instance(&args[0], &args[1])))
            }
            Builtin::All => {
                reject_kwargs("all", &kwargs)?;
                let items = args
                    .first()
                    .ok_or_else(|| VmError::UnsupportedBuiltin("all arity".to_string()))?
                    .iter_items()?;
                Ok(Value::Bool(items.iter().all(Value::truthy)))
            }
            Builtin::Any => {
                reject_kwargs("any", &kwargs)?;
                let items = args
                    .first()
                    .ok_or_else(|| VmError::UnsupportedBuiltin("any arity".to_string()))?
                    .iter_items()?;
                Ok(Value::Bool(items.iter().any(Value::truthy)))
            }
            Builtin::MatchException => {
                reject_kwargs("__match_exception__", &kwargs)?;
                if args.len() != 2 {
                    return Err(VmError::UnsupportedBuiltin(
                        "__match_exception__ arity".to_string(),
                    ));
                }
                let exception_text = args[0].clone().stringify();
                let handler_text = args[1].clone().stringify();
                let handler_trimmed = handler_text.trim();
                if handler_trimmed.is_empty() || handler_trimmed == "_" {
                    return Ok(Value::Bool(true));
                }
                if handler_trimmed.ends_with("Error") || handler_trimmed.ends_with("Exception") {
                    let lowered = exception_text.to_lowercase();
                    let matches = match handler_trimmed {
                        "ZeroDivisionError" => {
                            lowered.contains("division by zero")
                                || lowered.contains("integer division or modulo by zero")
                                || lowered.contains("float floor division by zero")
                                || lowered.contains("float modulo")
                        }
                        "TypeError" => {
                            lowered.contains("type mismatch")
                                || lowered.contains("unsupported binary operation")
                                || lowered.contains("unsupported unary operation")
                        }
                        _ => exception_text.contains(handler_trimmed),
                    };
                    return Ok(Value::Bool(matches));
                }
                Ok(Value::Bool(true))
            }
            Builtin::FileExists => {
                reject_kwargs("अस्तित्व", &kwargs)?;
                let path = args
                    .first()
                    .ok_or_else(|| VmError::UnsupportedBuiltin("अस्तित्व arity".to_string()))?;
                Ok(Value::Bool(normalize_path(&path.stringify()).exists()))
            }
            Builtin::MakeDir => {
                reject_kwargs("बनाओ_निर्देशिका", &kwargs)?;
                let path = args
                    .first()
                    .ok_or_else(|| VmError::UnsupportedBuiltin("बनाओ_निर्देशिका arity".to_string()))?;
                // Python: os.makedirs(resolved, exist_ok=True) -> None.
                fs::create_dir_all(normalize_path(&path.stringify()))?;
                Ok(Value::Null)
            }
            Builtin::ReadFile => {
                reject_kwargs("पठन", &kwargs)?;
                let path = args
                    .first()
                    .ok_or_else(|| VmError::UnsupportedBuiltin("पठन arity".to_string()))?;
                // Python: open(resolved, 'r', encoding='utf-8').read() -> str.
                let text = fs::read_to_string(normalize_path(&path.stringify()))?;
                Ok(Value::Str(text))
            }
            Builtin::WriteFile => {
                let path = args
                    .first()
                    .ok_or_else(|| VmError::UnsupportedBuiltin("लेखन arity".to_string()))?;
                let content = args
                    .get(1)
                    .cloned()
                    .unwrap_or(Value::Null)
                    .stringify();
                let mode = match (args.get(2), kwargs.get("mode")) {
                    (Some(value), _) => value.stringify(),
                    (None, Some(value)) => value.stringify(),
                    (None, None) => "w".to_string(),
                };
                let resolved = normalize_path(&path.stringify());
                // Python: open(resolved, mode, encoding='utf-8').write(str).
                let mut file = OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(!mode.contains('a'))
                    .append(mode.contains('a'))
                    .open(&resolved)?;
                file.write_all(content.as_bytes())?;
                Ok(Value::Null)
            }
            Builtin::RemovePath => {
                reject_kwargs("मिटाओ", &kwargs)?;
                let path = args
                    .first()
                    .ok_or_else(|| VmError::UnsupportedBuiltin("मिटाओ arity".to_string()))?;
                let resolved = normalize_path(&path.stringify());
                // Python: silently succeed when the path is absent.
                if resolved.exists() {
                    fs::remove_file(&resolved)?;
                }
                Ok(Value::Null)
            }
            Builtin::ListDir => {
                reject_kwargs("सूची_निर्देशिका", &kwargs)?;
                let resolved = match args.first() {
                    Some(path) => normalize_path(&path.stringify()),
                    // Python: _list_dir(path='.') default argument.
                    None => normalize_path("."),
                };
                let mut names = Vec::new();
                for entry in fs::read_dir(&resolved)? {
                    let entry = entry?;
                    names.push(Value::Str(entry.file_name().to_string_lossy().into_owned()));
                }
                Ok(Value::List(Rc::new(RefCell::new(names))))
            }
            Builtin::MathCos => {
                reject_kwargs("_math_cos", &kwargs)?;
                Ok(Value::Float(args.first().cloned().unwrap_or(Value::Int(0)).to_f64()?.cos()))
            }
            Builtin::MathSin => {
                reject_kwargs("_math_sin", &kwargs)?;
                Ok(Value::Float(args.first().cloned().unwrap_or(Value::Int(0)).to_f64()?.sin()))
            }
            Builtin::MathTan => {
                reject_kwargs("_math_tan", &kwargs)?;
                Ok(Value::Float(args.first().cloned().unwrap_or(Value::Int(0)).to_f64()?.tan()))
            }
            Builtin::MathFloor => {
                reject_kwargs("_math_floor", &kwargs)?;
                // Python math.floor returns an int.
                Ok(Value::Int(args.first().cloned().unwrap_or(Value::Int(0)).to_f64()?.floor() as i64))
            }
            Builtin::MathCeil => {
                reject_kwargs("_math_ceil", &kwargs)?;
                Ok(Value::Int(args.first().cloned().unwrap_or(Value::Int(0)).to_f64()?.ceil() as i64))
            }
            Builtin::MathDegrees => {
                reject_kwargs("_math_degrees", &kwargs)?;
                Ok(Value::Float(args.first().cloned().unwrap_or(Value::Int(0)).to_f64()?.to_degrees()))
            }
            Builtin::MathRadians => {
                reject_kwargs("_math_radians", &kwargs)?;
                Ok(Value::Float(args.first().cloned().unwrap_or(Value::Int(0)).to_f64()?.to_radians()))
            }
            Builtin::ResultOk => {
                reject_kwargs("सिद्ध", &kwargs)?;
                Ok(Value::Tuple(vec![
                    Value::Str("सिद्ध".to_string()),
                    args.first().cloned().unwrap_or(Value::Null),
                ]))
            }
            Builtin::ResultErr => {
                reject_kwargs("असिद्ध", &kwargs)?;
                Ok(Value::Tuple(vec![
                    Value::Str("असिद्ध".to_string()),
                    args.first().cloned().unwrap_or(Value::Null),
                ]))
            }
            Builtin::ResultIsOk => {
                reject_kwargs("फल_सफल_है", &kwargs)?;
                Ok(Value::Bool(Self::result_tuple_has_tag(
                    args.first(),
                    "सिद्ध",
                )))
            }
            Builtin::ResultIsErr => {
                reject_kwargs("फल_विफल_है", &kwargs)?;
                Ok(Value::Bool(Self::result_tuple_has_tag(
                    args.first(),
                    "असिद्ध",
                )))
            }
            Builtin::ResultUnwrap => {
                reject_kwargs("फल_खोलो", &kwargs)?;
                match args.first() {
                    Some(value) if Self::result_tuple_has_tag(Some(value), "सिद्ध") => {
                        match value {
                            Value::Tuple(items) => Ok(items.get(1).cloned().unwrap_or(Value::Null)),
                            _ => Ok(Value::Null),
                        }
                    }
                    other => Err(VmError::UnsupportedBuiltin(format!(
                        "फल unwrap असफल: {}",
                        other.cloned().unwrap_or(Value::Null).stringify()
                    ))),
                }
            }
            Builtin::ResultError => {
                reject_kwargs("फल_त्रुटि", &kwargs)?;
                match args.first() {
                    Some(value) if Self::result_tuple_has_tag(Some(value), "असिद्ध") => {
                        match value {
                            Value::Tuple(items) => Ok(items.get(1).cloned().unwrap_or(Value::Null)),
                            _ => Ok(Value::Null),
                        }
                    }
                    other => Err(VmError::UnsupportedBuiltin(format!(
                        "फल error access असफल: {}",
                        other.cloned().unwrap_or(Value::Null).stringify()
                    ))),
                }
            }
            Builtin::Time => {
                reject_kwargs("समय", &kwargs)?;
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default();
                Ok(Value::Float(now.as_secs_f64()))
            }
            Builtin::Sleep => {
                reject_kwargs("निद्रा", &kwargs)?;
                let seconds = args.first().cloned().unwrap_or(Value::Int(0)).to_f64()?;
                if let Some(index) = self.active_green_thread {
                    if in_thread_top {
                        // Python's thread sleeps on its own OS thread while
                        // the main program continues; cooperatively, park the
                        // thread on the shared virtual clock and suspend its
                        // body (the trap saves the frame). Wake order is
                        // driven by main sleeps and the final join.
                        let wake = self.green_clock + seconds.max(0.0);
                        self.green_threads[index].parked = Some(wake);
                        return Err(VmError::GreenThreadPark(0));
                    }
                    // Sleep inside a nested call: Python still runs the
                    // thread concurrently; the cooperative model serializes
                    // this case (documented divergence) rather than losing
                    // the thread's continuation.
                    std::thread::sleep(std::time::Duration::from_secs_f64(
                        seconds.max(0.0),
                    ));
                    return Ok(Value::Null);
                }
                self.green_sleep_main(seconds);
                Ok(Value::Null)
            }
            Builtin::ThreadStart => {
                reject_kwargs("धागा_शुरू", &kwargs)?;
                let func = args.first().cloned().ok_or(VmError::StackUnderflow)?;
                let args_list = match args.get(1) {
                    Some(Value::List(items)) => items.borrow().clone(),
                    Some(Value::Null) | None => Vec::new(),
                    Some(other) => {
                        return Err(VmError::TypeMismatch {
                            expected: "list",
                            actual: other.type_name(),
                        })
                    }
                };
                self.start_green_thread(func, args_list)
            }
            Builtin::AsyncSleep => {
                reject_kwargs("async_sleep", &kwargs)?;
                let seconds = args.first().cloned().unwrap_or(Value::Int(0)).to_f64()?;
                // Python `_async_sleep` → `loop.request_sleep(seconds)` → a
                // `SleepRequest` awaitable with `wake_time = time.time() + s`.
                let seconds = seconds.max(0.0);
                Ok(Value::SleepRequestV(Rc::new(RefCell::new(
                    SleepRequestState {
                        seconds,
                        wake_time: unix_now() + seconds,
                        ready: false,
                    },
                ))))
            }
            Builtin::SetTimeout => {
                reject_kwargs("सेट_टाइमआउट", &kwargs)?;
                // Python `_set_timeout(callback, delay_ms)` — callback first,
                // delay in milliseconds.
                let callback = args.first().cloned().ok_or(VmError::StackUnderflow)?;
                let delay_ms = args.get(1).cloned().unwrap_or(Value::Int(0)).to_f64()?;
                let delay = (delay_ms / 1000.0).max(0.0);
                let timer = Rc::new(RefCell::new(TimerEntry {
                    delay,
                    next_fire: unix_now() + delay,
                    callback,
                    repeat: false,
                    cancelled: false,
                }));
                self.event_loop.timers.push(Rc::clone(&timer));
                Ok(Value::Timer(timer))
            }
            Builtin::SetInterval => {
                reject_kwargs("सेट_इंटरवल", &kwargs)?;
                let callback = args.first().cloned().ok_or(VmError::StackUnderflow)?;
                let interval_ms = args.get(1).cloned().unwrap_or(Value::Int(0)).to_f64()?;
                let delay = (interval_ms / 1000.0).max(0.0);
                let timer = Rc::new(RefCell::new(TimerEntry {
                    delay,
                    next_fire: unix_now() + delay,
                    callback,
                    repeat: true,
                    cancelled: false,
                }));
                self.event_loop.timers.push(Rc::clone(&timer));
                Ok(Value::Timer(timer))
            }
            Builtin::ClearTimeout => {
                reject_kwargs("क्लियर_टाइमआउट", &kwargs)?;
                let timer = args.first().cloned().ok_or(VmError::StackUnderflow)?;
                let Value::Timer(timer_ref) = timer else {
                    return Err(VmError::TypeMismatch {
                        expected: "Timer",
                        actual: timer.type_name(),
                    });
                };
                timer_ref.borrow_mut().cancelled = true;
                self.event_loop
                    .timers
                    .retain(|t| !Rc::ptr_eq(t, &timer_ref));
                Ok(Value::Null)
            }
            // ── पायथन_* bridge (runtime/stdlib/py_bridge.py) ──────────────
            Builtin::PythonImport => {
                reject_kwargs("पायथन_आयात", &kwargs)?;
                // py_bridge पायथन_आयात(*args) reads args[-1]; an empty call
                // raises IndexError("tuple index out of range") there.
                let module_value = args.last().ok_or_else(|| {
                    VmError::PythonBridge("tuple index out of range".to_string())
                })?;
                let Value::Str(module_name) = module_value else {
                    return Err(VmError::PythonBridge(format!(
                        "Error importing '{}': the 'name' parameter must be an str, not {}",
                        module_value.stringify(),
                        py_type_name(module_value)
                    )));
                };
                let session = self.ensure_py_session()?;
                let response = match session.borrow_mut().request(serde_json::json!({
                    "op": "import",
                    "module": module_name,
                })) {
                    Ok(response) => response,
                    Err(error) => {
                        return Err(VmError::ImportBridgeFailed(format!(
                            "python bridge session failed: {error}"
                        )));
                    }
                };
                if response.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
                    let message = response
                        .get("error")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("unknown python bridge error")
                        .to_string();
                    return Err(VmError::PythonBridge(message));
                }
                let encoded = response
                    .get("value")
                    .cloned()
                    .ok_or_else(|| {
                        VmError::ImportBridgeFailed("import response missing value".into())
                    })?;
                // py_bridge wraps the module as PythonObjectWrapper(module,
                // module_name) — the requested name rides along in errors.
                decode_py_value(&encoded, &session, &module_name)
            }
            Builtin::PythonRun => {
                reject_kwargs("पायथन_चलाओ", &kwargs)?;
                require_python_exec_consent("पायथन_चलाओ")?;
                // py_bridge पायथन_चलाओ(*args): code = args[0] (IndexError on
                // empty), optional globals dict as args[1].
                let code_value = args.first().ok_or_else(|| {
                    VmError::PythonBridge("tuple index out of range".to_string())
                })?;
                let Value::Str(code) = code_value else {
                    return Err(VmError::PythonBridge(
                        "Error executing Python code: exec() arg 1 must be a string, bytes or code object"
                            .to_string(),
                    ));
                };
                let globals_id = match args.get(1) {
                    None | Some(Value::Null) => None,
                    Some(Value::PyObject(handle)) => Some(handle.id),
                    Some(other) => {
                        return Err(VmError::PythonBridge(format!(
                            "Error executing Python code: globals must be a dict, not {}",
                            py_type_name(other)
                        )));
                    }
                };
                let session = self.ensure_py_session()?;
                let response = match session.borrow_mut().request(serde_json::json!({
                    "op": "exec",
                    "code": code,
                    "globals": globals_id,
                })) {
                    Ok(response) => response,
                    Err(error) => {
                        return Err(VmError::ImportBridgeFailed(format!(
                            "python bridge session failed: {error}"
                        )));
                    }
                };
                if response.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
                    let message = response
                        .get("error")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("unknown python bridge error")
                        .to_string();
                    return Err(VmError::PythonBridge(message));
                }
                let encoded = response
                    .get("value")
                    .cloned()
                    .ok_or_else(|| {
                        VmError::ImportBridgeFailed("exec response missing value".into())
                    })?;
                // py_bridge returns PythonObjectWrapper(globals_dict, "exec").
                decode_py_value(&encoded, &session, "exec")
            }
            Builtin::PythonEval => {
                reject_kwargs("पायथन_मूल्यांकन", &kwargs)?;
                require_python_exec_consent("पायथन_मूल्यांकन")?;
                // py_bridge पायथन_मूल्यांकन(*args) reads args[-1]; eval runs
                // in the bridge module's own globals (not exec's), matching
                // the reference VM.
                let expression_value = args.last().ok_or_else(|| {
                    VmError::PythonBridge("tuple index out of range".to_string())
                })?;
                let Value::Str(expression) = expression_value else {
                    return Err(VmError::PythonBridge(format!(
                        "Error evaluating '{}': eval() arg 1 must be a string, bytes or code object",
                        expression_value.stringify()
                    )));
                };
                let session = self.ensure_py_session()?;
                let response = match session.borrow_mut().request(serde_json::json!({
                    "op": "eval",
                    "expr": expression,
                })) {
                    Ok(response) => response,
                    Err(error) => {
                        return Err(VmError::ImportBridgeFailed(format!(
                            "python bridge session failed: {error}"
                        )));
                    }
                };
                if response.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
                    let message = response
                        .get("error")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("unknown python bridge error")
                        .to_string();
                    return Err(VmError::PythonBridge(message));
                }
                let encoded = response
                    .get("value")
                    .cloned()
                    .ok_or_else(|| {
                        VmError::ImportBridgeFailed("eval response missing value".into())
                    })?;
                // convert_to_vak names wrappers from a bare eval "python".
                decode_py_value(&encoded, &session, "python")
            }
            Builtin::Platform => {
                reject_kwargs("मंच", &kwargs)?;
                // Python platform.system(): Linux / Darwin / Windows / ....
                let system = match std::env::consts::OS {
                    "linux" => "Linux",
                    "macos" => "Darwin",
                    "windows" => "Windows",
                    "freebsd" => "FreeBSD",
                    "netbsd" => "NetBSD",
                    "openbsd" => "OpenBSD",
                    other => other,
                };
                Ok(Value::Str(system.to_string()))
            }
            Builtin::GetCwd => {
                reject_kwargs("कार्य_निर्देशिका", &kwargs)?;
                let cwd = std::env::current_dir()?;
                Ok(Value::Str(cwd.to_string_lossy().into_owned()))
            }
            Builtin::GetEnv => {
                reject_kwargs("परिवेश_प्राप्त", &kwargs)?;
                let name = args.first().cloned().unwrap_or(Value::Null).stringify();
                match std::env::var(&name) {
                    Ok(value) => Ok(Value::Str(value)),
                    Err(_) => Ok(args.get(1).cloned().unwrap_or(Value::Null)),
                }
            }
            Builtin::SetEnv => {
                reject_kwargs("परिवेश_सेट", &kwargs)?;
                let name = args.first().cloned().unwrap_or(Value::Null).stringify();
                let value = args.get(1).cloned().unwrap_or(Value::Null).stringify();
                // Python os.putenv writes into the process environment.
                std::env::set_var(&name, &value);
                Ok(Value::Null)
            }
            Builtin::SystemCommand => {
                reject_kwargs("प्रणाली_कमांड", &kwargs)?;
                let command = args.first().cloned().unwrap_or(Value::Null).stringify();
                // Python os.system runs through the platform shell.
                let status = std::process::Command::new("sh")
                    .arg("-c")
                    .arg(&command)
                    .status();
                match status {
                    Ok(status) => Ok(Value::Int(status.code().unwrap_or(-1) as i64)),
                    Err(_) => Ok(Value::Int(32512)), // sh: command not found (0x7f00)
                }
            }
            Builtin::Enumerate => {
                reject_kwargs("enumerate", &kwargs)?;
                let start = match args.get(1) {
                    Some(value) => value.to_i64()?,
                    None => 0,
                };
                let items = args
                    .first()
                    .cloned()
                    .unwrap_or(Value::Null)
                    .iter_items()?;
                let pairs = items
                    .into_iter()
                    .enumerate()
                    .map(|(index, item)| {
                        Value::Tuple(vec![Value::Int(start + index as i64), item])
                    })
                    .collect::<Vec<_>>();
                Ok(Value::List(Rc::new(RefCell::new(pairs))))
            }
            Builtin::Zip => {
                reject_kwargs("zip", &kwargs)?;
                let mut columns = Vec::with_capacity(args.len());
                for arg in &args {
                    columns.push(arg.iter_items()?);
                }
                let shortest = columns.iter().map(Vec::len).min().unwrap_or(0);
                let rows = (0..shortest)
                    .map(|index| {
                        Value::Tuple(
                            columns
                                .iter()
                                .map(|column| column[index].clone())
                                .collect::<Vec<_>>(),
                        )
                    })
                    .collect::<Vec<_>>();
                Ok(Value::List(Rc::new(RefCell::new(rows))))
            }
            Builtin::Map => {
                reject_kwargs("map", &kwargs)?;
                let callee = args.first().cloned().ok_or(VmError::StackUnderflow)?;
                let items = args
                    .get(1)
                    .cloned()
                    .unwrap_or(Value::Null)
                    .iter_items()?;
                let mut mapped = Vec::with_capacity(items.len());
                for item in items {
                    mapped.push(self.call_value(callee.clone(), vec![item], BTreeMap::new(), root, false)?);
                }
                Ok(Value::List(Rc::new(RefCell::new(mapped))))
            }
            Builtin::Filter => {
                reject_kwargs("filter", &kwargs)?;
                let callee = args.first().cloned().ok_or(VmError::StackUnderflow)?;
                let items = args
                    .get(1)
                    .cloned()
                    .unwrap_or(Value::Null)
                    .iter_items()?;
                let mut filtered = Vec::new();
                for item in items {
                    let keep = self.call_value(callee.clone(), vec![item.clone()], BTreeMap::new(), root, false)?;
                    if keep.truthy() {
                        filtered.push(item);
                    }
                }
                Ok(Value::List(Rc::new(RefCell::new(filtered))))
            }
            Builtin::JsonEncode => {
                reject_kwargs("जेसन_लिखो", &kwargs)?;
                let value = args.first().cloned().unwrap_or(Value::Null);
                Ok(Value::Str(json_encode(&value)?))
            }
            Builtin::JsonDecode => {
                reject_kwargs("जेसन_पढ़ो", &kwargs)?;
                let text = args.first().cloned().unwrap_or(Value::Null).stringify();
                let parsed: serde_json::Value = serde_json::from_str(&text)
                    .map_err(|error| VmError::UnsupportedBuiltin(format!("जेसन_पढ़ो: {error}")))?;
                Ok(json_to_value(&parsed))
            }
            Builtin::HttpGet => {
                reject_kwargs("जाल_लाओ", &kwargs)?;
                let url = args.first().cloned().unwrap_or(Value::Null).stringify();
                let headers = args.get(1).cloned().unwrap_or(Value::Null);
                Ok(crate::http_client::request("GET", &url, &headers, None))
            }
            Builtin::HttpPost => {
                reject_kwargs("जाल_भेजो", &kwargs)?;
                let url = args.first().cloned().unwrap_or(Value::Null).stringify();
                let body = args.get(1).cloned().unwrap_or(Value::Null);
                let headers = args.get(2).cloned().unwrap_or(Value::Null);
                Ok(crate::http_client::request("POST", &url, &headers, Some(body.stringify())))
            }
            Builtin::HttpPut => {
                reject_kwargs("जाल_पुट", &kwargs)?;
                let url = args.first().cloned().unwrap_or(Value::Null).stringify();
                let body = args.get(1).cloned().unwrap_or(Value::Null);
                let headers = args.get(2).cloned().unwrap_or(Value::Null);
                Ok(crate::http_client::request("PUT", &url, &headers, Some(body.stringify())))
            }
            Builtin::HttpDelete => {
                reject_kwargs("जाल_हटाओ", &kwargs)?;
                let url = args.first().cloned().unwrap_or(Value::Null).stringify();
                let headers = args.get(1).cloned().unwrap_or(Value::Null);
                Ok(crate::http_client::request("DELETE", &url, &headers, None))
            }
            Builtin::HttpDownload => {
                reject_kwargs("जाल_डाउनलोड", &kwargs)?;
                let url = args.first().cloned().unwrap_or(Value::Null).stringify();
                let path = args.get(1).cloned().unwrap_or(Value::Null).stringify();
                let headers = args.get(2).cloned().unwrap_or(Value::Null);
                let body = crate::http_client::request("GET", &url, &headers, None);
                let resolved = normalize_path(&path);
                if let Some(parent) = std::path::Path::new(&resolved).parent() {
                    let _ = fs::create_dir_all(parent);
                }
                match &body {
                    Value::Str(text) => match fs::write(&resolved, text.as_bytes()) {
                        Ok(()) => Ok(Value::Str(resolved.to_string_lossy().into_owned())),
                        Err(error) => Ok(Value::Str(format!("HTTP Error: {error}"))),
                    },
                    error_string => Ok(error_string.clone()),
                }
            }
            Builtin::RegexMatch => {
                reject_kwargs("रेगेक्स_खोज", &kwargs)?;
                let pattern = args.first().cloned().unwrap_or(Value::Null).stringify();
                let text = args.get(1).cloned().unwrap_or(Value::Null).stringify();
                Ok(Value::Bool(crate::regex_engine::matches(&pattern, &text)))
            }
            Builtin::RegexReplace => {
                reject_kwargs("रेगेक्स_बदलो", &kwargs)?;
                let pattern = args.first().cloned().unwrap_or(Value::Null).stringify();
                let replacement = args.get(1).cloned().unwrap_or(Value::Null).stringify();
                let text = args.get(2).cloned().unwrap_or(Value::Null).stringify();
                Ok(Value::Str(crate::regex_engine::replace(&pattern, &replacement, &text)))
            }
            Builtin::MatchPattern => {
                reject_kwargs("__match_pattern__", &kwargs)?;
                let value = args.first().cloned().unwrap_or(Value::Null);
                let spec = args.get(1).cloned().unwrap_or(Value::Null);
                Ok(match match_pattern_spec(&value, &spec) {
                    Some(bindings) => Value::Dict(Rc::new(RefCell::new(
                        bindings
                            .into_iter()
                            .map(|(name, bound)| (Value::Str(name), bound))
                            .collect::<Vec<_>>(),
                    ))),
                    None => Value::Null,
                })
            }
            Builtin::AtmaWrap => {
                reject_kwargs("आत्म_मूल्य", &kwargs)?;
                crate::atmalipi::wrap_ignoring_note(self, &args)
            }
            Builtin::AtmaReadBhav => {
                reject_kwargs("भाव_पढ़ो", &kwargs)?;
                let tag = args.first().cloned().unwrap_or(Value::Null).stringify();
                Ok(Value::Str(crate::atmalipi::read_bhav(&tag)))
            }
            Builtin::AtmaReadAvastha => {
                reject_kwargs("अवस्था_पढ़ो", &kwargs)?;
                let tag = args.first().cloned().unwrap_or(Value::Null).stringify();
                Ok(Value::Str(crate::atmalipi::read_avastha(&tag)))
            }
            Builtin::AtmaAllBhav => {
                reject_kwargs("सभी_भाव", &kwargs)?;
                Ok(Value::List(Rc::new(RefCell::new(crate::atmalipi::all_bhav()))))
            }
            Builtin::AtmaAllAvastha => {
                reject_kwargs("सभी_अवस्था", &kwargs)?;
                Ok(Value::List(Rc::new(RefCell::new(crate::atmalipi::all_avastha()))))
            }
            Builtin::AtmaHistory => {
                reject_kwargs("आत्म_इतिहास", &kwargs)?;
                let records: Vec<Value> = self
                    .atma_history
                    .iter()
                    .map(|handle| Value::Dict(Rc::new(RefCell::new(handle.borrow().to_dict_pairs()))))
                    .collect();
                Ok(Value::List(Rc::new(RefCell::new(records))))
            }
            Builtin::AtmaIs => {
                reject_kwargs("आत्म_है", &kwargs)?;
                Ok(Value::Bool(matches!(args.first(), Some(Value::Atma(_)))))
            }
            Builtin::AtmaBhav => {
                reject_kwargs("आत्म_भाव", &kwargs)?;
                let value = match args.first() {
                    Some(Value::Atma(handle)) => handle
                        .borrow()
                        .bhav
                        .clone()
                        .filter(|text| !text.is_empty())
                        .unwrap_or_else(|| "शून्य".to_string()),
                    _ => "शून्य".to_string(),
                };
                Ok(Value::Str(value))
            }
            Builtin::AtmaAvastha => {
                reject_kwargs("आत्म_अवस्था", &kwargs)?;
                let value = match args.first() {
                    Some(Value::Atma(handle)) => handle
                        .borrow()
                        .avastha
                        .clone()
                        .filter(|text| !text.is_empty())
                        .unwrap_or_else(|| "शून्य".to_string()),
                    _ => "शून्य".to_string(),
                };
                Ok(Value::Str(value))
            }
            Builtin::AtmaRoot => {
                reject_kwargs("आत्म_मूल", &kwargs)?;
                match args.first() {
                    Some(Value::Atma(handle)) => Ok(handle.borrow().value.clone()),
                    Some(other) => Ok(other.clone()),
                    None => Ok(Value::Null),
                }
            }
            Builtin::DharmaCreate => {
                if args.len() < 2 {
                    return Err(VmError::UnsupportedBuiltin("धर्म_निर्माण: नाम और सार चाहिए".to_string()));
                }
                crate::semantic::create_dharma_spec(
                    &args[0],
                    &args[1],
                    args.get(2),
                    args.get(3),
                    args.get(4).unwrap_or(&Value::Str(String::new())),
                )
                .map_err(|error| VmError::UnsupportedBuiltin(format!("धर्म_निर्माण: {error}")))
            }
            Builtin::DharmaCheck => {
                if args.len() < 2 {
                    return Err(VmError::UnsupportedBuiltin("धर्म_जाँच: धर्म और मूल्य चाहिए".to_string()));
                }
                crate::semantic::validate_dharma_value(&args[0], &args[1])
                    .map_err(|error| VmError::UnsupportedBuiltin(format!("धर्म_जाँच: {error}")))
            }
            Builtin::DharmaValid => {
                if args.len() < 2 {
                    return Err(VmError::UnsupportedBuiltin("धर्म_जाँच: धर्म और मूल्य चाहिए".to_string()));
                }
                let report = crate::semantic::validate_dharma_value(&args[0], &args[1])
                    .map_err(|error| VmError::UnsupportedBuiltin(format!("धर्म_जाँच: {error}")))?;
                Ok(Value::Bool(dict_field_truthy(&report, "valid")))
            }
            Builtin::KarakaSignature => {
                if args.len() < 2 {
                    return Err(VmError::UnsupportedBuiltin(
                        "कारक_हस्ताक्षर: क्रिया और पैरामीटर_सूची चाहिए".to_string(),
                    ));
                }
                crate::semantic::build_karaka_signature(&args[0], &args[1])
                    .map_err(|error| VmError::UnsupportedBuiltin(format!("कारक_हस्ताक्षर: {error}")))
            }
            Builtin::KarakaCheck => {
                if args.len() < 2 {
                    return Err(VmError::UnsupportedBuiltin(
                        "कारक_जाँच: हस्ताक्षर और प्रदत्त_भूमिकाएँ चाहिए".to_string(),
                    ));
                }
                crate::semantic::validate_karaka_roles(&args[0], &args[1])
                    .map_err(|error| VmError::UnsupportedBuiltin(format!("कारक_जाँच: {error}")))
            }
            Builtin::NyayaReport => {
                if args.len() < 5 {
                    return Err(VmError::UnsupportedBuiltin(
                        "न्याय_सिद्धि_रिपोर्ट: प्रतिज्ञा, हेतु, उदाहरण, उपनय, निगमन चाहिए".to_string(),
                    ));
                }
                Ok(crate::semantic::validate_nyaya_syllogism(&args[0], &args[1], &args[2], &args[3], &args[4]))
            }
            Builtin::NyayaValid => {
                if args.len() < 5 {
                    return Err(VmError::UnsupportedBuiltin(
                        "न्याय_सिद्धि_रिपोर्ट: प्रतिज्ञा, हेतु, उदाहरण, उपनय, निगमन चाहिए".to_string(),
                    ));
                }
                let report = crate::semantic::validate_nyaya_syllogism(&args[0], &args[1], &args[2], &args[3], &args[4]);
                Ok(Value::Bool(dict_field_truthy(&report, "valid")))
            }
            Builtin::PadarthaClassify => {
                if args.is_empty() {
                    return Ok(Value::Str("अभाव".to_string()));
                }
                Ok(Value::Str(
                    crate::semantic::classify_padartha(&args[0]).to_string(),
                ))
            }
            Builtin::SansmaticDefine => {
                let name = args.first().cloned().unwrap_or(Value::Null).stringify();
                let properties = args.get(1).cloned().unwrap_or(Value::Null);
                let mut logs = Vec::new();
                let value = self.sansmatic.define(&name, &properties, &mut logs)?;
                self.emit_sansmatic_logs(logs);
                Ok(value)
            }
            Builtin::SansmaticAssert => {
                if args.len() < 3 {
                    return Err(VmError::UnsupportedBuiltin(
                        "दावा इकाई संबंध गुण [प्रमाण] — three arguments required".to_string(),
                    ));
                }
                let entity = args[0].stringify();
                let relation = args[1].stringify();
                let property = args[2].stringify();
                let proof_id = args.get(3).map(|value| value.stringify()).filter(|text| !text.is_empty() && text != "None");
                let mut logs = Vec::new();
                let value = self.sansmatic.assert_fact(&entity, &relation, &property, proof_id, &mut logs)?;
                self.emit_sansmatic_logs(logs);
                Ok(value)
            }
            Builtin::SansmaticRule => {
                if args.len() < 6 {
                    return Err(VmError::UnsupportedBuiltin(
                        "नियम: premise and conclusion triples required".to_string(),
                    ));
                }
                let mut logs = Vec::new();
                let value = self.sansmatic.rule(
                    (&args[0].stringify(), &args[1].stringify(), &args[2].stringify()),
                    (&args[3].stringify(), &args[4].stringify(), &args[5].stringify()),
                    &mut logs,
                )?;
                self.emit_sansmatic_logs(logs);
                Ok(value)
            }
            Builtin::SansmaticEvaluate => {
                let entity = args.first().cloned().unwrap_or(Value::Null).stringify();
                let relation = args.get(1).cloned().unwrap_or(Value::Null).stringify();
                let property = args.get(2).cloned().unwrap_or(Value::Null).stringify();
                let mut logs = Vec::new();
                let value = self.sansmatic.evaluate(&entity, &relation, &property, &mut logs)?;
                self.emit_sansmatic_logs(logs);
                Ok(value)
            }
            Builtin::SansmaticIsProvable => {
                let entity = args.first().cloned().unwrap_or(Value::Null).stringify();
                let relation = args.get(1).cloned().unwrap_or(Value::Null).stringify();
                let property = args.get(2).cloned().unwrap_or(Value::Null).stringify();
                Ok(Value::Bool(self.sansmatic.is_provable(&entity, &relation, &property)))
            }
            Builtin::SansmaticBackwardChain => {
                if args.len() < 3 {
                    return Err(VmError::UnsupportedBuiltin(
                        "पश्च_सिद्ध_है: three arguments required".to_string(),
                    ));
                }
                let statement = Value::Tuple(vec![
                    Value::Str(args[0].stringify()),
                    Value::Str(args[1].stringify()),
                    Value::Str(args[2].stringify()),
                ]);
                Ok(Value::Bool(self.sansmatic.backward_chain(&statement)))
            }
            Builtin::ProofLog => Ok(self.sansmatic.get_log()),
            Builtin::ProofSummary => Ok(self.sansmatic.summary()),
            Builtin::ProofSummaryText => Ok(self.sansmatic.summary_text()),
            Builtin::ProofSnapshot => Ok(self.sansmatic.snapshot()),
            Builtin::ProofRestore => Ok(self.sansmatic.restore(args.first())),
            Builtin::ProofReset => {
                self.sansmatic.reset();
                Ok(Value::Null)
            }
            Builtin::TheoremList => {
                let tag = args.first().map(|value| value.stringify());
                Ok(self.sansmatic.list_theorems(tag.as_deref()))
            }
            Builtin::TheoremDetails => {
                match args.first() {
                    Some(name) => Ok(self.sansmatic.theorem_details(&name.stringify())),
                    None => Ok(Value::Null),
                }
            }
            Builtin::TheoremRegister => {
                if args.len() < 4 {
                    return Err(VmError::UnsupportedBuiltin(
                        "प्रमेय_तथ्य: name and fact triple required".to_string(),
                    ));
                }
                let statement = Value::Tuple(vec![
                    Value::Str(args[1].stringify()),
                    Value::Str(args[2].stringify()),
                    Value::Str(args[3].stringify()),
                ]);
                self.sansmatic.register_theorem(&args[0].stringify(), &statement)
            }
            Builtin::TheoremRegisterRule => {
                if args.len() < 7 {
                    return Err(VmError::UnsupportedBuiltin(
                        "प्रमेय_नियम: name, premise triple, conclusion triple required".to_string(),
                    ));
                }
                let premise = Value::Tuple(vec![
                    Value::Str(args[1].stringify()),
                    Value::Str(args[2].stringify()),
                    Value::Str(args[3].stringify()),
                ]);
                let conclusion = Value::Tuple(vec![
                    Value::Str(args[4].stringify()),
                    Value::Str(args[5].stringify()),
                    Value::Str(args[6].stringify()),
                ]);
                self.sansmatic.register_rule_theorem(&args[0].stringify(), &premise, &conclusion)
            }
            Builtin::ProofTrace => {
                let limit = args.first().map(|value| value.stringify().trim().parse::<usize>().ok()).unwrap_or(None);
                Ok(self.sansmatic.trace_events(limit))
            }
            Builtin::ProofTraceText => {
                let limit = args.first().map(|value| value.stringify().trim().parse::<usize>().ok()).unwrap_or(None);
                Ok(self.sansmatic.trace_text(limit))
            }
            Builtin::ProofTree => {
                if args.len() < 3 {
                    return Err(VmError::UnsupportedBuiltin(
                        "प्रमाण_वृक्ष: three arguments required".to_string(),
                    ));
                }
                let statement = Value::Tuple(vec![
                    Value::Str(args[0].stringify()),
                    Value::Str(args[1].stringify()),
                    Value::Str(args[2].stringify()),
                ]);
                Ok(self.sansmatic.proof_tree(&statement, 20))
            }
            Builtin::ProofTreeText => {
                if args.len() < 3 {
                    return Err(VmError::UnsupportedBuiltin(
                        "प्रमाण_वृक्ष_पाठ: three arguments required".to_string(),
                    ));
                }
                let statement = Value::Tuple(vec![
                    Value::Str(args[0].stringify()),
                    Value::Str(args[1].stringify()),
                    Value::Str(args[2].stringify()),
                ]);
                Ok(self.sansmatic.proof_tree_text(&statement, 20))
            }
            Builtin::ProofExplain => {
                if args.len() < 3 {
                    return Err(VmError::UnsupportedBuiltin(
                        "प्रमाण_व्याख्या: three arguments required".to_string(),
                    ));
                }
                let statement = Value::Tuple(vec![
                    Value::Str(args[0].stringify()),
                    Value::Str(args[1].stringify()),
                    Value::Str(args[2].stringify()),
                ]);
                Ok(self.sansmatic.explain(&statement, 20).value)
            }
            Builtin::ProofExplainText => {
                if args.len() < 3 {
                    return Err(VmError::UnsupportedBuiltin(
                        "प्रमाण_व्याख्या_पाठ: three arguments required".to_string(),
                    ));
                }
                let statement = Value::Tuple(vec![
                    Value::Str(args[0].stringify()),
                    Value::Str(args[1].stringify()),
                    Value::Str(args[2].stringify()),
                ]);
                Ok(self.sansmatic.explain_text(&statement, 20))
            }
            Builtin::Unsupported(name) => Err(VmError::UnsupportedBuiltin(name)),
        }
    }

    /// `_resolve_chitra_color` from the branch runtime: strings resolve
    /// through the color tables; existing ChitraColor values pass through.
    fn chitra_color(value: &Value) -> Result<crate::chitrakala::ChitraColor, VmError> {
        match value {
            Value::Str(name) => crate::chitrakala::get_color(name),
            Value::Color(color) => Ok(color.clone()),
            other => Err(VmError::UnsupportedBuiltin(format!(
                "chitra color must be a name, got {}",
                other.type_name()
            ))),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn call_chitra_builtin(
        &mut self,
        builtin: Builtin,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
    ) -> Result<Value, VmError> {
        use crate::chitrakala::{self as ch, ChitraColor};

        // Python int() coercion for coordinates/sizes.
        let int_arg = |value: Option<&Value>| -> Result<i64, VmError> {
            let value = value.cloned().unwrap_or(Value::Int(0));
            match value {
                Value::Int(v) => Ok(v),
                Value::Float(v) => Ok(v.trunc() as i64),
                Value::Bool(v) => Ok(if v { 1 } else { 0 }),
                Value::Str(ref text) => text.trim().parse::<i64>().map_err(|_| VmError::TypeMismatch {
                    expected: "int-compatible string",
                    actual: "str",
                }),
                other => Err(VmError::TypeMismatch {
                    expected: "int-compatible",
                    actual: other.type_name(),
                }),
            }
        };
        // Python bool() coercion for fill flags.
        let bool_arg = |value: Option<&Value>| -> bool { value.map(|v| v.truthy()).unwrap_or(false) };
        let canvas_arg = |value: Option<&Value>| -> Result<Rc<RefCell<ch::ChitraCanvas>>, VmError> {
            match value {
                Some(Value::Canvas(canvas)) => Ok(canvas.clone()),
                Some(other) => Err(VmError::TypeMismatch {
                    expected: "ChitraCanvas",
                    actual: other.type_name(),
                }),
                None => Err(VmError::StackUnderflow),
            }
        };

        match builtin {
            Builtin::ChitraCanvas => {
                reject_kwargs("_chitra_canvas", &kwargs)?;
                let w = int_arg(args.first())?;
                let h = int_arg(args.get(1))?;
                let background = match args.get(2) {
                    Some(color) => Some(Self::chitra_color(color)?),
                    None => None,
                };
                let canvas = ch::ChitraCanvas::new(w, h, background)?;
                Ok(Value::Canvas(Rc::new(RefCell::new(canvas))))
            }
            Builtin::ChitraFill => {
                reject_kwargs("_chitra_fill", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let color = Self::chitra_color(args.get(1).unwrap_or(&Value::Str("black".into())))?;
                canvas.borrow_mut().fill(color);
                Ok(Value::Null)
            }
            Builtin::ChitraPoint => {
                reject_kwargs("_chitra_point", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let x = int_arg(args.get(1))?;
                let y = int_arg(args.get(2))?;
                let color = match args.get(3) {
                    Some(color) => Self::chitra_color(color)?,
                    None => ch::get_color("black")?,
                };
                ch::draw_point(&mut canvas.borrow_mut(), x, y, color);
                Ok(Value::Null)
            }
            Builtin::ChitraLine => {
                reject_kwargs("_chitra_line", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let x0 = int_arg(args.get(1))?;
                let y0 = int_arg(args.get(2))?;
                let x1 = int_arg(args.get(3))?;
                let y1 = int_arg(args.get(4))?;
                let color = match args.get(5) {
                    Some(color) => Self::chitra_color(color)?,
                    None => ch::get_color("black")?,
                };
                ch::draw_line(&mut canvas.borrow_mut(), x0, y0, x1, y1, color);
                Ok(Value::Null)
            }
            Builtin::ChitraCircle => {
                reject_kwargs("_chitra_circle", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let x = int_arg(args.get(1))?;
                let y = int_arg(args.get(2))?;
                let r = int_arg(args.get(3))?;
                let color = match args.get(4) {
                    Some(color) => Self::chitra_color(color)?,
                    None => ch::get_color("black")?,
                };
                let fill = bool_arg(args.get(5));
                ch::draw_circle(&mut canvas.borrow_mut(), x, y, r, color, fill);
                Ok(Value::Null)
            }
            Builtin::ChitraRect => {
                reject_kwargs("_chitra_rect", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let x = int_arg(args.get(1))?;
                let y = int_arg(args.get(2))?;
                let w = int_arg(args.get(3))?;
                let h = int_arg(args.get(4))?;
                let color = match args.get(5) {
                    Some(color) => Self::chitra_color(color)?,
                    None => ch::get_color("black")?,
                };
                let fill = bool_arg(args.get(6));
                ch::draw_rectangle(&mut canvas.borrow_mut(), x, y, w, h, color, fill);
                Ok(Value::Null)
            }
            Builtin::ChitraPolygon => {
                reject_kwargs("_chitra_polygon", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let points = match args.get(1) {
                    Some(Value::List(items)) => items.borrow().clone(),
                    Some(Value::Tuple(items)) => items.clone(),
                    Some(other) => {
                        return Err(VmError::TypeMismatch {
                            expected: "polygon point list",
                            actual: other.type_name(),
                        })
                    }
                    None => return Err(VmError::StackUnderflow),
                };
                let mut coords: Vec<(i64, i64)> = Vec::with_capacity(points.len());
                for point in &points {
                    let xy = match point {
                        Value::List(items) => items.borrow().clone(),
                        Value::Tuple(items) => items.clone(),
                        other => {
                            return Err(VmError::TypeMismatch {
                                expected: "polygon point",
                                actual: other.type_name(),
                            })
                        }
                    };
                    let x = match xy.first() {
                        Some(v) => int_arg(Some(v))?,
                        None => 0,
                    };
                    let y = match xy.get(1) {
                        Some(v) => int_arg(Some(v))?,
                        None => 0,
                    };
                    coords.push((x, y));
                }
                let color = match args.get(2) {
                    Some(color) => Self::chitra_color(color)?,
                    None => ch::get_color("black")?,
                };
                let fill = bool_arg(args.get(3));
                ch::draw_polygon(&mut canvas.borrow_mut(), &coords, color, fill)?;
                Ok(Value::Null)
            }
            Builtin::ChitraText => {
                reject_kwargs("_chitra_text", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let x = int_arg(args.get(1))?;
                let y = int_arg(args.get(2))?;
                let text = args.get(3).cloned().unwrap_or(Value::Null).stringify();
                // Python: `font = None if isinstance(font_arg, str) else font_arg`
                // — every runtime call ends up with the default 8x8 font.
                let size = int_arg(args.get(5)).unwrap_or(1);
                let color = match args.get(6) {
                    Some(color) => Self::chitra_color(color)?,
                    None => ch::get_color("black")?,
                };
                ch::draw_text(&mut canvas.borrow_mut(), x, y, &text, color, size);
                Ok(args.first().cloned().unwrap_or(Value::Null))
            }
            Builtin::ChitraTextCentered => {
                reject_kwargs("_chitra_text_centered", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let y = int_arg(args.get(1))?;
                let text = args.get(2).cloned().unwrap_or(Value::Null).stringify();
                let color = match args.get(3) {
                    Some(color) => Self::chitra_color(color)?,
                    None => ch::get_color("black")?,
                };
                let scale = int_arg(args.get(4)).unwrap_or(1);
                ch::draw_text_centered(&mut canvas.borrow_mut(), y, &text, color, scale);
                Ok(args.first().cloned().unwrap_or(Value::Null))
            }
            Builtin::ChitraSave => {
                reject_kwargs("_chitra_save", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let path = args.get(1).cloned().unwrap_or(Value::Null).stringify();
                ch::save_png(&canvas.borrow(), &normalize_path(&path).to_string_lossy())?;
                Ok(Value::Null)
            }
            Builtin::ChitraLoad => {
                reject_kwargs("_chitra_load", &kwargs)?;
                let path = args.first().cloned().unwrap_or(Value::Null).stringify();
                let canvas = ch::load_png(&normalize_path(&path).to_string_lossy())?;
                Ok(Value::Canvas(Rc::new(RefCell::new(canvas))))
            }
            Builtin::ChitraColor => {
                reject_kwargs("_chitra_color", &kwargs)?;
                let name = args.first().cloned().unwrap_or(Value::Null).stringify();
                Ok(Value::Color(ch::get_color(&name)?))
            }
            Builtin::ChitraColors => {
                reject_kwargs("_chitra_colors", &kwargs)?;
                let names = ch::list_colors()
                    .into_iter()
                    .map(Value::Str)
                    .collect::<Vec<_>>();
                Ok(Value::List(Rc::new(RefCell::new(names))))
            }
            Builtin::ChitraWidth => {
                reject_kwargs("_chitra_width", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let width = canvas.borrow().width;
                Ok(Value::Int(width))
            }
            Builtin::ChitraHeight => {
                reject_kwargs("_chitra_height", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let height = canvas.borrow().height;
                Ok(Value::Int(height))
            }
            Builtin::ChitraPixelGet => {
                reject_kwargs("_chitra_pixel_get", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let x = int_arg(args.get(1))?;
                let y = int_arg(args.get(2))?;
                let color = canvas.borrow().get_pixel(x, y)?;
                Ok(Value::Color(color))
            }
            Builtin::ChitraPixelSet => {
                reject_kwargs("_chitra_pixel_set", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let x = int_arg(args.get(1))?;
                let y = int_arg(args.get(2))?;
                let color = Self::chitra_color(args.get(3).unwrap_or(&Value::Str("black".into())))?;
                canvas.borrow_mut().set_pixel(x, y, color);
                Ok(args.first().cloned().unwrap_or(Value::Null))
            }
            Builtin::ChitraClear => {
                reject_kwargs("_chitra_clear", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let color = match args.get(1) {
                    Some(color) => Self::chitra_color(color)?,
                    None => ch::get_color("white")?,
                };
                canvas.borrow_mut().fill(color);
                Ok(args.first().cloned().unwrap_or(Value::Null))
            }
            Builtin::ChitraGradient => {
                reject_kwargs("_chitra_gradient", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let c1 = Self::chitra_color(args.get(1).unwrap_or(&Value::Str("black".into())))?;
                let c2 = Self::chitra_color(args.get(2).unwrap_or(&Value::Str("white".into())))?;
                ch::gradient_builtin(&mut canvas.borrow_mut(), c1, c2);
                Ok(args.first().cloned().unwrap_or(Value::Null))
            }
            Builtin::ChitraRotate => {
                reject_kwargs("_chitra_rotate", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let angle = match args.get(1) {
                    Some(Value::Float(v)) => *v,
                    Some(Value::Int(v)) => *v as f64,
                    Some(Value::Bool(v)) => {
                        if *v {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    Some(_) | None => 0.0,
                };
                let borrowed = canvas.borrow();
                let center_x = match args.get(2) {
                    Some(v) => int_arg(Some(v))?,
                    None => borrowed.width / 2,
                };
                let center_y = match args.get(3) {
                    Some(v) => int_arg(Some(v))?,
                    None => borrowed.height / 2,
                };
                let rotated = ch::effects::rotate(&borrowed, angle, center_x, center_y);
                drop(borrowed);
                Ok(Value::Canvas(Rc::new(RefCell::new(rotated))))
            }
            Builtin::ChitraMandala => {
                reject_kwargs("_chitra_mandala", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                let center_x = match args.get(1) {
                    Some(v) => int_arg(Some(v))?,
                    None => canvas.borrow().width / 2,
                };
                let center_y = match args.get(2) {
                    Some(v) => int_arg(Some(v))?,
                    None => canvas.borrow().height / 2,
                };
                let radius = match args.get(3) {
                    Some(v) => int_arg(Some(v))?,
                    None => canvas.borrow().width.min(canvas.borrow().height) / 3,
                };
                let petals = match args.get(4) {
                    Some(v) => int_arg(Some(v))?.max(1),
                    None => 12,
                };
                let palette: Vec<ChitraColor> = match args.get(5) {
                    Some(Value::List(items)) => items
                        .borrow()
                        .iter()
                        .map(Self::chitra_color)
                        .collect::<Result<Vec<_>, _>>()?,
                    Some(Value::Tuple(items)) => items
                        .iter()
                        .map(Self::chitra_color)
                        .collect::<Result<Vec<_>, _>>()?,
                    Some(other) => vec![Self::chitra_color(other)?],
                    None => vec![
                        ch::get_color("red")?,
                        ch::get_color("green")?,
                        ch::get_color("blue")?,
                        ch::get_color("yellow")?,
                    ],
                };
                ch::effects::mandala_pattern(&mut canvas.borrow_mut(), center_x, center_y, radius, petals, &palette);
                Ok(args.first().cloned().unwrap_or(Value::Null))
            }
            Builtin::ChitraKaleidoscope => {
                reject_kwargs("_chitra_kaleidoscope", &kwargs)?;
                let canvas = canvas_arg(args.first())?;
                // Python: segments = max(2, int(args[1])) if len(args) > 1 else 8.
                let segments = match args.get(1) {
                    Some(v) => int_arg(Some(v))?.max(2),
                    None => 8,
                };
                let result = ch::effects::kaleidoscope(&canvas.borrow(), segments);
                Ok(Value::Canvas(Rc::new(RefCell::new(result))))
            }
            Builtin::Unsupported(name) => Err(VmError::UnsupportedBuiltin(name)),
            other_builtin => {
                // Non-chitra builtins must never reach this helper.
                let _ = other_builtin;
                Err(VmError::UnsupportedBuiltin("chitra dispatch".to_string()))
            }
        }
    }

    /// Sansmatic verbose logging mirrors Python's `sys.stdout.write` inside
    /// `_log` — messages interleave with program output in call order.
    fn emit_sansmatic_logs(&mut self, logs: Vec<String>) {
        for message in logs {
            self.output.push_str(&message);
            self.output.push('\n');
        }
    }

    /// Python `_vak_result_is_ok` / `_vak_result_is_err`: a 2-tuple whose
    /// first element equals the tag string.
    fn result_tuple_has_tag(value: Option<&Value>, tag: &str) -> bool {
        match value {
            Some(Value::Tuple(items)) if items.len() == 2 => {
                items.first().map(|head| head.cmp_eq(&Value::Str(tag.to_string()))).unwrap_or(false)
            }
            _ => false,
        }
    }
}

/// Python `json.dumps(obj, ensure_ascii=False)` — hand-rolled to preserve
/// Vak dict insertion order and Python's key-coercion rules.
fn json_encode(value: &Value) -> Result<String, VmError> {
    let mut out = String::new();
    json_encode_into(value, &mut out)?;
    Ok(out)
}

fn json_encode_into(value: &Value, out: &mut String) -> Result<(), VmError> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Int(v) => out.push_str(&v.to_string()),
        Value::Float(v) => {
            if !v.is_finite() {
                return Err(VmError::UnsupportedBuiltin(
                    "जेसन_लिखो: Out of range float values are not JSON compliant".to_string(),
                ));
            }
            let mut text = v.to_string();
            if !text.contains('.') && !text.contains('e') && !text.contains('E') {
                text.push_str(".0");
            }
            out.push_str(&text);
        }
        Value::Str(text) => json_encode_string(text, out),
        Value::List(items) => {
            out.push('[');
            for (index, item) in items.borrow().iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                json_encode_into(item, out)?;
            }
            out.push(']');
        }
        // Python json serializes tuples as arrays too.
        Value::Tuple(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                json_encode_into(item, out)?;
            }
            out.push(']');
        }
        Value::Dict(items) => {
            out.push('{');
            for (index, (key, entry)) in items.borrow().iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                json_encode_into(&Value::Str(json_dict_key(key)?), out)?;
                out.push_str(": ");
                json_encode_into(entry, out)?;
            }
            out.push('}');
        }
        other => {
            return Err(VmError::UnsupportedBuiltin(format!(
                "जेसन_लिखो: Object of type {} is not JSON serializable",
                other.type_name()
            )));
        }
    }
    Ok(())
}

/// Python json.dumps dict-key coercion: str/int/float/bool/None become
/// strings ("true"/"false"/"null"), everything else is a TypeError.
fn json_dict_key(key: &Value) -> Result<String, VmError> {
    match key {
        Value::Str(text) => Ok(text.clone()),
        Value::Int(v) => Ok(v.to_string()),
        Value::Bool(true) => Ok("true".to_string()),
        Value::Bool(false) => Ok("false".to_string()),
        Value::Null => Ok("null".to_string()),
        Value::Float(v) => {
            let mut text = v.to_string();
            if !text.contains('.') && !text.contains('e') && !text.contains('E') {
                text.push_str(".0");
            }
            Ok(text)
        }
        other => Err(VmError::UnsupportedBuiltin(format!(
            "जेसन_लिखो: keys must be str, int, float, bool or None, not {}",
            other.type_name()
        ))),
    }
}

fn json_encode_string(text: &str, out: &mut String) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            control if (control as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", control as u32));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

/// Python `json.loads` result mapping (with insertion-order objects).
fn json_to_value(parsed: &serde_json::Value) -> Value {
    match parsed {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(flag) => Value::Bool(*flag),
        serde_json::Value::Number(number) => {
            if let Some(int) = number.as_i64() {
                Value::Int(int)
            } else if let Some(uint) = number.as_u64() {
                Value::Int(uint as i64)
            } else {
                Value::Float(number.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(text) => Value::Str(text.clone()),
        serde_json::Value::Array(items) => {
            Value::List(Rc::new(RefCell::new(items.iter().map(json_to_value).collect())))
        }
        serde_json::Value::Object(map) => {
            let entries = map
                .iter()
                .map(|(key, value)| (Value::Str(key.clone()), json_to_value(value)))
                .collect::<Vec<_>>();
            Value::Dict(Rc::new(RefCell::new(entries)))
        }
    }
}

/// Read a "valid"-style boolean field out of a report dict.
fn dict_field_truthy(report: &Value, key: &str) -> bool {
    match report {
        Value::Dict(items) => items
            .borrow()
            .iter()
            .find(|(entry_key, _)| entry_key.cmp_eq(&Value::Str(key.to_string())))
            .map(|(_, value)| value.truthy())
            .unwrap_or(false),
        _ => false,
    }
}

/// Python `_match_pattern_spec` (runtime/src/vm.py): match `value` against a
/// compiler-emitted pattern spec tuple. Returns the binding dict, or None
/// when the pattern does not match.
fn match_pattern_spec(value: &Value, spec: &Value) -> Option<BTreeMap<String, Value>> {
    let items = match spec {
        Value::Tuple(items) if !items.is_empty() => items,
        _ => return None,
    };
    let kind = items.first()?.stringify();
    match kind.as_str() {
        "wildcard" => Some(BTreeMap::new()),
        "bind" => {
            let name = items.get(1)?.stringify();
            let mut bindings = BTreeMap::new();
            bindings.insert(name, value.clone());
            Some(bindings)
        }
        "literal" => {
            let expected = items.get(1)?;
            if value.cmp_eq(expected) {
                Some(BTreeMap::new())
            } else {
                None
            }
        }
        "sequence" => {
            let sequence_kind = items.get(1)?.stringify();
            let element_specs = match items.get(2)? {
                Value::List(items) => items.borrow().clone(),
                Value::Tuple(items) => items.clone(),
                _ => return None,
            };
            let rest_name = match items.get(3)? {
                Value::Null => None,
                other => Some(other.stringify()),
            };
            // Python: 'list' matches only lists, 'tuple' only tuples.
            let elements: Vec<Value> = match (sequence_kind.as_str(), value) {
                ("list", Value::List(items)) => items.borrow().clone(),
                ("tuple", Value::Tuple(items)) => items.clone(),
                _ => return None,
            };
            if rest_name.is_none() && elements.len() != element_specs.len() {
                return None;
            }
            if rest_name.is_some() && elements.len() < element_specs.len() {
                return None;
            }
            let mut bindings = BTreeMap::new();
            for (index, element_spec) in element_specs.iter().enumerate() {
                let matched = match_pattern_spec(&elements[index], element_spec)?;
                bindings = merge_pattern_bindings(bindings, matched)?;
            }
            if let Some(rest) = rest_name {
                let remainder: Vec<Value> = elements[element_specs.len()..].to_vec();
                let rest_value = if sequence_kind == "list" {
                    Value::List(Rc::new(RefCell::new(remainder)))
                } else {
                    Value::Tuple(remainder)
                };
                bindings.insert(rest, rest_value);
            } else if elements.len() != element_specs.len() {
                return None;
            }
            Some(bindings)
        }
        "call" => {
            let callee_name = items.get(1)?.stringify();
            let arg_specs = match items.get(2)? {
                Value::List(items) => items.borrow().clone(),
                Value::Tuple(items) => items.clone(),
                _ => return None,
            };
            // Python: ('call', name, ...) matches a tagged-union tuple whose
            // first element is the variant name, or a VakInstance of a class
            // with the same name (attrs become the arguments in dict order).
            let args: Vec<Value> = match value {
                Value::Tuple(items)
                    if !items.is_empty() && items[0].cmp_eq(&Value::Str(callee_name.clone())) =>
                {
                    items[1..].to_vec()
                }
                Value::List(items)
                    if !items.borrow().is_empty()
                        && items.borrow()[0].cmp_eq(&Value::Str(callee_name.clone())) =>
                {
                    items.borrow()[1..].to_vec()
                }
                Value::Instance(instance) => {
                    let instance = instance.borrow();
                    if instance.klass.name != callee_name {
                        return None;
                    }
                    instance.attrs.values().cloned().collect::<Vec<_>>()
                }
                _ => return None,
            };
            if args.len() != arg_specs.len() {
                return None;
            }
            let mut bindings = BTreeMap::new();
            for (arg_value, arg_spec) in args.iter().zip(arg_specs.iter()) {
                let matched = match_pattern_spec(arg_value, arg_spec)?;
                bindings = merge_pattern_bindings(bindings, matched)?;
            }
            Some(bindings)
        }
        _ => None,
    }
}

/// Python `_merge_pattern_bindings`: conflicting duplicate bindings mean the
/// pattern does not match.
fn merge_pattern_bindings(
    left: BTreeMap<String, Value>,
    right: BTreeMap<String, Value>,
) -> Option<BTreeMap<String, Value>> {
    let mut merged = left;
    for (key, value) in right {
        if let Some(existing) = merged.get(&key) {
            if !existing.cmp_eq(&value) {
                return None;
            }
        }
        merged.insert(key, value);
    }
    Some(merged)
}

fn reject_kwargs(name: &str, kwargs: &BTreeMap<String, Value>) -> Result<(), VmError> {
    if kwargs.is_empty() {
        Ok(())
    } else {
        Err(VmError::UnsupportedBuiltin(format!("{name} kwargs")))
    }
}

/// Python type name of a native value (used in bridge TypeError strings —
/// the reference VM passes raw values across, so Python's own type names
/// appear in the resulting error messages).
fn py_type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Int(_) => "int",
        Value::Float(_) => "float",
        Value::Str(_) => "str",
        Value::List(_) => "list",
        Value::Tuple(_) => "tuple",
        Value::Dict(_) => "dict",
        Value::Set(_) => "set",
        _ => "object",
    }
}

/// Python `_lookup_imported_module_attr`: scan the frame's locals (last
/// assigned first) for module objects and read the named attribute from them.
/// Bare imported names (`आयात गणित` + `निरपेक्ष(...)`) resolve through this
/// fallback in the Python VM, so the native VM must mirror it.
fn lookup_imported_module_attr(locals: &[Value], name: &str) -> Option<Value> {
    locals.iter().rev().find_map(|value| match value {
        Value::Module(module) => module.attrs.get(name).cloned(),
        _ => None,
    })
}

/// Python-style total ordering used by list.sort(): numbers compare
/// numerically (bools as 0/1), strings lexicographically, mixed types fall
/// back to an error which callers handle with a stringify comparison.
fn value_total_cmp(left: &Value, right: &Value) -> Result<std::cmp::Ordering, VmError> {
    let as_f64 = |value: &Value| -> Option<f64> {
        match value {
            Value::Int(raw) => Some(*raw as f64),
            Value::Float(raw) => Some(*raw),
            Value::Bool(flag) => Some(if *flag { 1.0 } else { 0.0 }),
            _ => None,
        }
    };
    match (left, right) {
        (Value::Str(a), Value::Str(b)) => Ok(a.cmp(b)),
        _ => {
            let (Some(a), Some(b)) = (as_f64(left), as_f64(right)) else {
                return Err(VmError::UnsupportedBinary {
                    op: "SORT",
                    left: left.type_name(),
                    right: right.type_name(),
                });
            };
            Ok(a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal))
        }
    }
}

/// Python `os.path.abspath` equivalent: join relative paths onto the current
/// working directory and collapse `.`/`..` components lexically. Unlike
/// `fs::canonicalize`, this works for paths that do not exist yet.
fn normalize_path(raw: &str) -> PathBuf {
    let path = Path::new(raw);
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        match env::current_dir() {
            Ok(cwd) => cwd.join(path),
            Err(_) => path.to_path_buf(),
        }
    };
    let mut normalized = PathBuf::new();
    for component in joined.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                // Pop the last real component when possible.
                if !normalized.pop() {
                    normalized.push("..");
                }
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

fn is_internal_binding_name(name: &str) -> bool {
    name.starts_with("__imported_module_") || (name.starts_with('<') && name.ends_with('>'))
}

fn module_name_candidates(module_name: &str) -> Vec<String> {
    let aliases = BTreeMap::from([
        ("गणित", "ganit"),
        ("गणित_विस्तारित", "ganit_vistarit"),
        ("भाषा_प्रसादन", "bhasha_prasadan"),
        ("तर्क_शास्त्र", "tarka_shastra"),
        ("संग्रह", "sangrah"),
        ("संग्रह_विस्तारित", "sangrah_vistarit"),
        ("डेटा_संग्रह", "data_sangrah"),
        ("कंटेनर_संग्रह", "container_sangrah"),
        ("मैट्रिक्स_गणित", "matrix_ganit"),
        ("संभावना", "sambhavana"),
        ("उपयोगिता", "upayogita"),
        ("रेखा_गणित", "rekha_ganit"),
        ("धागा", "dhaaga"),
        ("फाइल", "file"),
        ("कूटलेख", "kootlekh"),
        ("नियमित", "niyamit"),
        ("मूल", "mool"),
        ("यादृच्छ", "yadricha"),
        ("उन्नत_सांख्यिकी", "unnata_sankhyiki"),
    ]);

    let mut candidates = vec![module_name.to_string()];
    if let Some(alias) = aliases.get(module_name) {
        if !candidates.iter().any(|candidate| candidate == alias) {
            candidates.push((*alias).to_string());
        }
    }
    candidates
}

fn module_search_dirs(current_bytecode: &BytecodeAbi) -> Vec<PathBuf> {
    let mut search_dirs = Vec::new();
    let mut add_dir = |path: PathBuf| {
        if !search_dirs.iter().any(|existing| existing == &path) {
            search_dirs.push(path);
        }
    };

    if let Some(source_path) = &current_bytecode.source_path {
        if let Some(parent) = Path::new(source_path).parent() {
            add_dir(parent.to_path_buf());
        }
    }

    if let Ok(current_dir) = env::current_dir() {
        add_dir(current_dir.clone());
        add_dir(current_dir.join("वाक्_ग्रंथालय"));
        for ancestor in current_dir.ancestors() {
            let runtime_dir = ancestor.join("runtime");
            if runtime_dir.exists() {
                add_dir(runtime_dir.clone());
                add_dir(runtime_dir.join("stdlib"));
            }
            let project_dir = ancestor.to_path_buf();
            add_dir(project_dir.join("वाक्_ग्रंथालय"));
        }
    }

    if let Ok(exe_path) = env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            for ancestor in exe_dir.ancestors() {
                let runtime_dir = ancestor.join("runtime");
                if runtime_dir.exists() {
                    add_dir(runtime_dir.clone());
                    add_dir(runtime_dir.join("stdlib"));
                }
            }
        }
    }

    if let Ok(stdlib_dir) = env::var("VAK_STDLIB_DIR") {
        add_dir(PathBuf::from(stdlib_dir));
    }

    search_dirs
}

fn find_project_root() -> Option<PathBuf> {
    if let Ok(root) = env::var("VAK_PROJECT_ROOT") {
        let root = PathBuf::from(root);
        if root.join("runtime").join("export_abi.py").exists() {
            return Some(root);
        }
    }

    let mut candidates = Vec::new();
    if let Ok(current_dir) = env::current_dir() {
        candidates.push(current_dir);
    }
    if let Ok(exe_path) = env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push(exe_dir.to_path_buf());
        }
    }

    for start in candidates {
        for ancestor in start.ancestors() {
            let export_script = ancestor.join("runtime").join("export_abi.py");
            if export_script.exists() {
                return Some(ancestor.to_path_buf());
            }
        }
    }

    None
}

fn python_command_candidates() -> Vec<(String, Vec<String>)> {
    let mut candidates = Vec::new();
    if let Ok(python) = env::var("VAK_PYTHON") {
        if !python.trim().is_empty() {
            candidates.push((python, Vec::new()));
        }
    }
    candidates.push(("python".to_string(), Vec::new()));
    candidates.push(("python3".to_string(), Vec::new()));
    candidates.push(("py".to_string(), vec!["-3".to_string()]));
    candidates
}

fn adopt_module_value(
    value: Value,
    module_root: Rc<BytecodeAbi>,
    module_env: &Rc<RefCell<BTreeMap<String, Value>>>,
) -> Value {
    match value {
        // Fill in the defining-module identity only when absent: values that
        // were themselves imported (`आयात नाम से module`) must keep their
        // original defining module's root/env, exactly like Python's tuples.
        Value::FunctionRef {
            name,
            is_async,
            root,
            module_env: existing_env,
            env,
        } => Value::FunctionRef {
            name,
            is_async,
            root: root.or(Some(module_root)),
            module_env: existing_env.or_else(|| Some(Rc::clone(module_env))),
            env,
        },
        Value::Class(class) => Value::Class(Rc::new(VakClass {
            name: class.name.clone(),
            methods: class.methods.clone(),
            root: Some(class.root.clone().unwrap_or(module_root)),
            // A class carries its own BUILD_CLASS namespace snapshot; only
            // fall back to the module env when it has none.
            module_env: class
                .module_env
                .clone()
                .or_else(|| Some(Rc::clone(module_env))),
        })),
        other => other,
    }
}

fn get_attr(object: Value, attr_name: &str) -> Result<Value, VmError> {
    match object {
        // py_bridge wrappers resolve attributes through the bridge session
        // (PythonObjectWrapper.__getattr__ semantics).
        Value::PyObject(handle) => handle.get_attr(attr_name),
        Value::Instance(instance) => {
            let instance_ref = instance.borrow();
            if let Some(value) = instance_ref.attrs.get(attr_name) {
                Ok(value.clone())
            } else if instance_ref.klass.methods.contains_key(attr_name) {
                Ok(Value::BoundMethod {
                    object: Box::new(Value::Instance(instance.clone())),
                    method_name: attr_name.to_string(),
                })
            } else {
                Err(VmError::AttributeNotFound {
                    target: instance_ref.klass.name.clone(),
                    attribute: attr_name.to_string(),
                })
            }
        }
        Value::Module(module) => module.attrs.get(attr_name).cloned().ok_or_else(|| VmError::AttributeNotFound {
            target: format!("module {}", module.name),
            attribute: attr_name.to_string(),
        }),
        Value::Class(class) => {
            if class.methods.contains_key(attr_name) {
                Ok(Value::FunctionRef {
                    name: attr_name.to_string(),
                    is_async: false,
                    root: class.root.clone(),
                    module_env: class.module_env.clone(),
                    env: None,
                })
            } else {
                Err(VmError::AttributeNotFound {
                    target: format!("class {}", class.name),
                    attribute: attr_name.to_string(),
                })
            }
        }
        other => Err(VmError::AttributeNotFound {
            target: other.type_name().to_string(),
            attribute: attr_name.to_string(),
        }),
    }
}

fn set_attr(object: &Value, attr_name: &str, value: Value) -> Result<(), VmError> {
    match object {
        Value::Instance(instance) => {
            instance.borrow_mut().attrs.insert(attr_name.to_string(), value);
            Ok(())
        }
        // setattr on a py_bridge wrapper mutates the wrapper object itself
        // (its real __dict__), silently succeeding while the wrapped Python
        // object stays untouched — exactly what the reference VM does.
        Value::PyObject(_) => Ok(()),
        other => Err(VmError::AttributeNotFound {
            target: other.type_name().to_string(),
            attribute: attr_name.to_string(),
        }),
    }
}

fn max_or_min(args: Vec<Value>, want_max: bool) -> Result<Value, VmError> {
    let mut candidates = if args.len() == 1 {
        args[0].iter_items()?
    } else {
        args
    };
    let Some(mut best) = candidates.pop() else {
        return Err(VmError::UnsupportedBuiltin("empty candidate set".to_string()));
    };
    for candidate in candidates {
        let better = if want_max {
            best.cmp_lt(&candidate)?
        } else {
            candidate.cmp_lt(&best)?
        };
        if better {
            best = candidate;
        }
    }
    Ok(best)
}

fn pop(stack: &mut Vec<Value>) -> Result<Value, VmError> {
    stack.pop().ok_or(VmError::StackUnderflow)
}

fn pop_n(stack: &mut Vec<Value>, count: usize) -> Result<Vec<Value>, VmError> {
    if stack.len() < count {
        return Err(VmError::StackUnderflow);
    }
    let start = stack.len() - count;
    Ok(stack.drain(start..).collect())
}

fn pop_kwargs(stack: &mut Vec<Value>) -> Result<BTreeMap<String, Value>, VmError> {
    let actual = stack.last().map(Value::type_name).unwrap_or("null");
    let Value::Dict(items) = pop(stack)? else {
        return Err(VmError::TypeMismatch {
            expected: "dict",
            actual,
        });
    };
    let mut kwargs = BTreeMap::new();
    for (key, value) in items.borrow().iter() {
        let Value::Str(name) = key else {
            return Err(VmError::InvalidKeywordKey(key.type_name()));
        };
        kwargs.insert(name.clone(), value.clone());
    }
    Ok(kwargs)
}

/// Python bools are an int subclass, so arithmetic (`// % **`) treats them
/// as 0/1 and returns ints. Normalize before numeric dispatch.
fn normalize_bool(value: &Value) -> Value {
    match value {
        Value::Bool(flag) => Value::Int(if *flag { 1 } else { 0 }),
        other => other.clone(),
    }
}

fn bitwise(
    left: &Value,
    right: &Value,
    op: &'static str,
    int_op: fn(i64, i64) -> i64,
) -> Result<Value, VmError> {
    let as_int = |value: &Value| -> Option<i64> {
        match value {
            Value::Int(raw) => Some(*raw),
            Value::Bool(flag) => Some(if *flag { 1 } else { 0 }),
            _ => None,
        }
    };
    match (left, right) {
        (Value::Bool(a), Value::Bool(b)) => {
            let joined = int_op(if *a { 1 } else { 0 }, if *b { 1 } else { 0 });
            Ok(Value::Bool(joined != 0))
        }
        _ => {
            let (Some(a), Some(b)) = (as_int(left), as_int(right)) else {
                return Err(VmError::UnsupportedBinary {
                    op,
                    left: left.type_name(),
                    right: right.type_name(),
                });
            };
            Ok(Value::Int(int_op(a, b)))
        }
    }
}

/// Python "~x": bools coerce to ints and the result is always an int.
fn bitwise_not(value: &Value) -> Result<Value, VmError> {
    match value {
        Value::Int(raw) => Ok(Value::Int(!raw)),
        Value::Bool(flag) => Ok(Value::Int(!(if *flag { 1 } else { 0 }))),
        other => Err(VmError::UnsupportedUnary {
            op: "BNOT",
            actual: other.type_name(),
        }),
    }
}

/// Python "<<"/">>" with explicit range errors and i64 overflow checks.
fn shift(left: &Value, right: &Value, op: &'static str, left_shift: bool) -> Result<Value, VmError> {
    let as_int = |value: &Value| -> Result<i64, VmError> {
        match value {
            Value::Int(raw) => Ok(*raw),
            Value::Bool(flag) => Ok(if *flag { 1 } else { 0 }),
            _ => Err(VmError::UnsupportedBinary {
                op,
                left: left.type_name(),
                right: right.type_name(),
            }),
        }
    };
    let amount = as_int(right)?;
    if amount < 0 {
        return Err(VmError::UnsupportedValue("negative shift count"));
    }
    if amount >= 64 {
        // i64 shifts by >= 64 are undefined; Python would use bigints, we
        // surface an explicit error instead.
        return Err(VmError::UnsupportedValue("shift count exceeds i64 range"));
    }
    let base = as_int(left)?;
    let shifted = if left_shift {
        base.checked_shl(amount as u32)
    } else {
        base.checked_shr(amount as u32)
    };
    shifted
        .map(Value::Int)
        .ok_or(VmError::UnsupportedValue("shift result exceeds i64 range"))
}

fn make_slice_value(start: &Value, stop: &Value, step: &Value) -> Result<SliceValue, VmError> {
    let parse = |value: &Value| -> Result<Option<i64>, VmError> {
        if matches!(value, Value::Null) {
            Ok(None)
        } else {
            Ok(Some(value.to_i64()?))
        }
    };

    let parsed = SliceValue {
        start: parse(start)?,
        stop: parse(stop)?,
        step: parse(step)?,
    };
    if parsed.step == Some(0) {
        return Err(VmError::DivisionByZero);
    }
    Ok(parsed)
}

fn slice_indices(len: usize, slice: &SliceValue) -> Result<Vec<usize>, VmError> {
    if len == 0 {
        return Ok(Vec::new());
    }

    let len_i = len as i64;
    let step = slice.step.unwrap_or(1);
    if step == 0 {
        return Err(VmError::DivisionByZero);
    }

    let mut indices = Vec::new();
    if step > 0 {
        let mut start = slice.start.unwrap_or(0);
        let mut stop = slice.stop.unwrap_or(len_i);
        if start < 0 {
            start += len_i;
        }
        if stop < 0 {
            stop += len_i;
        }
        start = start.clamp(0, len_i);
        stop = stop.clamp(0, len_i);
        let mut current = start;
        while current < stop {
            indices.push(current as usize);
            current += step;
        }
    } else {
        let mut start = slice.start.unwrap_or(len_i - 1);
        let mut stop = slice.stop.unwrap_or(-1);
        if start < 0 {
            start += len_i;
        }
        if stop < 0 {
            stop += len_i;
        }
        start = start.clamp(-1, len_i - 1);
        stop = stop.clamp(-1, len_i - 1);
        let mut current = start;
        while current > stop {
            if current >= 0 && current < len_i {
                indices.push(current as usize);
            }
            current += step;
        }
    }

    Ok(indices)
}

fn index_get(object: &Value, index: &Value) -> Result<Value, VmError> {
    match object {
        Value::List(items) => {
            if let Value::Slice(slice) = index {
                let borrowed = items.borrow();
                let indices = slice_indices(borrowed.len(), slice)?;
                let out = indices
                    .into_iter()
                    .map(|idx| borrowed[idx].clone())
                    .collect::<Vec<_>>();
                return Ok(Value::List(Rc::new(RefCell::new(out))));
            }
            let idx = normalized_index(items.borrow().len(), index)?;
            Ok(items.borrow()[idx].clone())
        }
        Value::Tuple(items) => {
            if let Value::Slice(slice) = index {
                let indices = slice_indices(items.len(), slice)?;
                let out = indices
                    .into_iter()
                    .map(|idx| items[idx].clone())
                    .collect::<Vec<_>>();
                return Ok(Value::Tuple(out));
            }
            let idx = normalized_index(items.len(), index)?;
            Ok(items[idx].clone())
        }
        Value::Str(text) => {
            // ASCII fast path: byte indexing == char indexing, so a
            // single-character read is O(1) instead of collecting the whole
            // char vector (O(n) per access — quadratic in scan loops).
            // Non-ASCII keeps the exact code-point semantics.
            if text.is_ascii() {
                let bytes = text.as_bytes();
                if let Value::Slice(slice) = index {
                    let indices = slice_indices(bytes.len(), slice)?;
                    let out = indices
                        .into_iter()
                        .map(|idx| bytes[idx] as char)
                        .collect::<String>();
                    return Ok(Value::Str(out));
                }
                let idx = normalized_index(bytes.len(), index)?;
                return Ok(Value::Str((bytes[idx] as char).to_string()));
            }
            let chars = text.chars().collect::<Vec<_>>();
            if let Value::Slice(slice) = index {
                let indices = slice_indices(chars.len(), slice)?;
                let out = indices
                    .into_iter()
                    .map(|idx| chars[idx])
                    .collect::<String>();
                return Ok(Value::Str(out));
            }
            let idx = normalized_index(chars.len(), index)?;
            Ok(Value::Str(chars[idx].to_string()))
        }
        Value::Dict(items) => {
            for (key, value) in items.borrow().iter() {
                if key.cmp_eq(index) {
                    return Ok(value.clone());
                }
            }
            Err(VmError::IndexOutOfRange)
        }
        other => Err(VmError::TypeMismatch {
            expected: "indexable value",
            actual: other.type_name(),
        }),
    }
}

fn index_set(object: &Value, index: &Value, value: Value) -> Result<(), VmError> {
    match object {
        Value::List(items) => {
            let idx = normalized_index(items.borrow().len(), index)?;
            items.borrow_mut()[idx] = value;
            Ok(())
        }
        Value::Dict(items) => {
            let mut items_ref = items.borrow_mut();
            if let Some((_, existing_value)) = items_ref.iter_mut().find(|(key, _)| key.cmp_eq(index)) {
                *existing_value = value;
            } else {
                items_ref.push((index.clone(), value));
            }
            Ok(())
        }
        other => Err(VmError::TypeMismatch {
            expected: "mutable indexed value",
            actual: other.type_name(),
        }),
    }
}

fn normalized_index(len: usize, index: &Value) -> Result<usize, VmError> {
    let raw = match index {
        Value::Int(value) => *value,
        Value::Float(value) => value.trunc() as i64,
        other => return Err(VmError::InvalidIndexType(other.type_name())),
    };
    let adjusted = if raw < 0 { len as i64 + raw } else { raw };
    if adjusted < 0 || adjusted as usize >= len {
        return Err(VmError::IndexOutOfRange);
    }
    Ok(adjusted as usize)
}

fn value_has_attr(value: &Value, attr_name: &str) -> bool {
    match value {
        Value::Instance(instance) => {
            let instance = instance.borrow();
            instance.attrs.contains_key(attr_name) || instance.klass.methods.contains_key(attr_name)
        }
        Value::Module(module) => module.attrs.contains_key(attr_name),
        Value::Class(class) => class.methods.contains_key(attr_name),
        Value::List(_) => matches!(
            attr_name,
            "append" | "जोड़ो" | "pop" | "निकालो" | "हटाओ" | "clear" | "स्वच्छ"
                | "extend" | "विस्तार" | "count" | "गणना" | "index" | "अनुक्रमणिका"
                | "reverse" | "विपरीत" | "sort" | "क्रमबद्ध"
        ),
        Value::Dict(_) => matches!(attr_name, "keys" | "कुंजियाँ" | "values" | "मान" | "get"),
        Value::Str(_) => matches!(attr_name, "upper" | "उच्च" | "lower" | "निम्न" | "strip" | "छाँटो" | "split" | "विभाजन"),
        _ => false,
    }
}

fn value_is_instance(value: &Value, target: &Value) -> bool {
    match target {
        Value::Class(class) => matches!(value, Value::Instance(instance) if instance.borrow().klass.name == class.name),
        Value::Str(name) => match name.as_str() {
            "bool" | "बूलियन" => matches!(value, Value::Bool(_)),
            "int" => matches!(value, Value::Int(_)),
            "float" => matches!(value, Value::Float(_)),
            "str" | "तार" => matches!(value, Value::Str(_)),
            "list" | "सूची" => matches!(value, Value::List(_)),
            "set" | "समुच्चय" => matches!(value, Value::Set(_)),
            "tuple" | "टपल" => matches!(value, Value::Tuple(_)),
            "dict" | "शब्दकोश" => matches!(value, Value::Dict(_)),
            "function" | "कार्य" => matches!(
                value,
                Value::FunctionRef { .. } | Value::Builtin(_) | Value::BoundMethod { .. }
            ),
            "module" | "मॉड्यूल" => matches!(value, Value::Module(_)),
            class_name => matches!(value, Value::Instance(instance) if instance.borrow().klass.name == class_name),
        },
        _ => false,
    }
}

fn find_function<'a>(bytecode: &'a BytecodeAbi, name: &str) -> Option<&'a BytecodeAbi> {
    if let Some(function) = bytecode.functions.get(name) {
        return Some(function);
    }
    for function in bytecode.functions.values() {
        if let Some(found) = find_function(function, name) {
            return Some(found);
        }
    }
    None
}

fn read_u16(code: &[u8], offset: usize) -> Result<u16, VmError> {
    let hi = *code.get(offset).ok_or(VmError::InvalidJump(offset as isize))? as u16;
    let lo = *code
        .get(offset + 1)
        .ok_or(VmError::InvalidJump((offset + 1) as isize))? as u16;
    Ok((hi << 8) | lo)
}

fn read_i16(code: &[u8], offset: usize) -> Result<i16, VmError> {
    Ok(read_u16(code, offset)? as i16)
}

fn jump_target(pc: usize, instruction_size: usize, offset: isize, code_len: usize) -> Result<usize, VmError> {
    let target = pc as isize + instruction_size as isize + offset;
    if target < 0 || target as usize > code_len {
        return Err(VmError::InvalidJump(target));
    }
    Ok(target as usize)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::rc::Rc;

    use crate::abi::{AbiEnvelope, AbiValue, BytecodeAbi};

    use super::{Value, Vm};

    fn empty_bytecode(name: &str) -> BytecodeAbi {
        BytecodeAbi {
            constants_values: RefCell::new(Vec::new()),
            defaults_values: RefCell::new(Vec::new()),
            name: name.to_string(),
            source_path: None,
            code: Vec::new(),
            constants: Vec::new(),
            var_names: Vec::new(),
            param_names: Vec::new(),
            functions: BTreeMap::new(),
            defaults: Vec::new(),
            varargs_name: None,
            num_params: 0,
            global_names: Vec::new(),
            local_names: BTreeSet::new(),
            closure_names: BTreeSet::new(),
            nonlocal_names: BTreeSet::new(),
            type_hints: BTreeMap::new(),
            is_async: false,
            vibhakti_signature: None,
        }
    }

    #[test]
    fn executes_basic_arithmetic_program() {
        let envelope = AbiEnvelope::parse_str(
            r#"
            {
              "format": "vak_bytecode_abi",
              "version": 1,
              "bytecode": {
                "name": "<module>",
                "code": [1,0,0,1,0,1,16,112,255],
                "constants": [
                  {"kind":"int","value":40},
                  {"kind":"int","value":2}
                ],
                "var_names": [],
                "param_names": [],
                "functions": {},
                "defaults": [],
                "varargs_name": null,
                "num_params": 0,
                "global_names": [],
                "type_hints": {},
                "is_async": false,
                "vibhakti_signature": null
              }
            }
            "#,
        )
        .expect("valid ABI JSON");

        let result = Vm::run_envelope(&envelope).expect("program executes");
        assert_eq!(result.output, "42");
        assert!(result.top.is_none());
    }

    #[test]
    fn executes_user_function_calls_with_defaults_and_kwargs() {
        let mut add_bc = empty_bytecode("mul_add");
        add_bc.code = vec![0x02, 0x00, 0x02, 0x01, 0x12, 0x02, 0x02, 0x10, 0x51];
        add_bc.var_names = vec!["x".to_string(), "y".to_string(), "z".to_string()];
        add_bc.param_names = add_bc.var_names.clone();
        add_bc.num_params = 3;
        add_bc.defaults = vec![
            AbiValue::Null,
            AbiValue::Int { value: 2 },
            AbiValue::Int { value: 1 },
        ];

        let mut module = empty_bytecode("<module>");
        module.var_names = vec!["mul_add".to_string()];
        module.constants = vec![
            AbiValue::CallableRef {
                callable_kind: "function".to_string(),
                name: "mul_add".to_string(),
                is_async: Some(false),
            },
            AbiValue::Int { value: 5 },
            AbiValue::Int { value: 3 },
            AbiValue::Str {
                value: "z".to_string(),
            },
            AbiValue::Str {
                value: "\n".to_string(),
            },
        ];
        module.functions.insert("mul_add".to_string(), add_bc);
        module.code = vec![
            0x01, 0x00, 0x00, 0x03, 0x00,
            0x02, 0x00, 0x01, 0x00, 0x01, 0x50, 0x01, 0x70,
            0x01, 0x00, 0x04, 0x70,
            0x02, 0x00, 0x01, 0x00, 0x01, 0x01, 0x00, 0x02, 0x01, 0x00, 0x03, 0x61, 0x01, 0x56, 0x01, 0x70,
            0x01, 0x00, 0x04, 0x70,
            0xff,
        ];

        let mut vm = Vm::new();
        let result = vm.run(Rc::new(module)).expect("function calls execute");
        assert_eq!(result.output, "11\n13\n");
    }

    #[test]
    fn value_stringify_matches_pythonish_style() {
        let list = Value::List(std::rc::Rc::new(std::cell::RefCell::new(vec![
            Value::Int(1),
            Value::Bool(true),
            Value::Str("vak".to_string()),
        ])));
        // Python `print([1, True, "vak"])` renders string elements quoted:
        // "[1, True, 'vak']".
        assert_eq!(list.to_string(), "[1, True, 'vak']");
    }

    // ── पायथन_* bridge value protocol ──────────────────────────────────────

    use std::cell::RefCell;
    use super::{decode_py_value, encode_py_arg, py_type_name, Builtin};

    fn idle_py_session() -> Rc<RefCell<super::PySession>> {
        // A session with no child process: scalar encode/decode never
        // touches the transport, so this is safe for protocol tests.
        Rc::new(RefCell::new(super::PySession {
            child: None,
            stdin: None,
            stdout: None,
        }))
    }

    #[test]
    fn pybridge_encode_matches_convert_to_python() {
        use serde_json::json;
        assert_eq!(encode_py_arg(&Value::Null).unwrap(), json!({"t": "none"}));
        assert_eq!(encode_py_arg(&Value::Int(5)).unwrap(), json!({"t": "int", "v": 5}));
        assert_eq!(
            encode_py_arg(&Value::Str("हि".into())).unwrap(),
            json!({"t": "str", "v": "हि"})
        );
        // JSON cannot carry non-finite floats; they ship as tagged strings.
        assert_eq!(
            encode_py_arg(&Value::Float(f64::NAN)).unwrap(),
            json!({"t": "float_str", "v": "NaN"})
        );
        // Vak tuples stay tuples on the Python side.
        assert_eq!(
            encode_py_arg(&Value::Tuple(vec![Value::Int(1), Value::Bool(true)])).unwrap(),
            json!({"t": "tuple", "v": [{"t": "int", "v": 1}, {"t": "bool", "v": true}]})
        );
        // Dict pairs keep insertion order (the driver rebuilds a dict).
        let dict = Value::Dict(Rc::new(RefCell::new(vec![
            (Value::Str("b".into()), Value::Int(1)),
            (Value::Str("a".into()), Value::Int(2)),
        ])));
        assert_eq!(
            encode_py_arg(&dict).unwrap(),
            json!({"t": "dict", "v": [[{"t": "str", "v": "b"}, {"t": "int", "v": 1}],
                [{"t": "str", "v": "a"}, {"t": "int", "v": 2}]]})
        );
        // Values with no Python-side representation become "unsupported"
        // (the reference VM passes them through raw).
        let encoded = encode_py_arg(&Value::Builtin(Builtin::VakStr)).unwrap();
        assert_eq!(encoded["t"], "unsupported");
    }

    #[test]
    fn pybridge_decode_matches_convert_to_vak() {
        use serde_json::json;
        let session = idle_py_session();
        assert!(matches!(
            decode_py_value(&json!({"t": "none"}), &session, "math").unwrap(),
            Value::Null
        ));
        assert!(matches!(
            decode_py_value(&json!({"t": "int", "v": 42}), &session, "math").unwrap(),
            Value::Int(42)
        ));
        assert!(matches!(
            decode_py_value(&json!({"t": "float_str", "v": "inf"}), &session, "math")
                .unwrap(),
            Value::Float(value) if value == f64::INFINITY
        ));
        // int payload beyond i64 → explicit bridge error (native ints are
        // 64-bit; the reference VM keeps Python bigints).
        let huge = json!({"t": "int", "v": 9_223_372_036_854_775_808_u64});
        assert!(decode_py_value(&huge, &session, "math").is_err());
        // list/tuple decode recursively.
        let list = decode_py_value(
            &json!({"t": "list", "v": [{"t": "int", "v": 1}, {"t": "str", "v": "अ"}]}),
            &session,
            "math",
        )
        .unwrap();
        let Value::List(items) = list else {
            panic!("expected list");
        };
        assert_eq!(items.borrow().len(), 2);
        // obj → handle: callables are WrappedCallable-like with func names,
        // types are PythonClassWrapper-like, the rest PythonObjectWrapper-like.
        let function = decode_py_value(
            &json!({"t": "obj", "id": 7, "type": "builtin_function_or_method",
                "is_type": false, "callable": true, "name": "sqrt"}),
            &session,
            "math",
        )
        .unwrap();
        let Value::PyObject(handle) = function else {
            panic!("expected PyObject");
        };
        assert_eq!(handle.id, 7);
        assert_eq!(handle.kind, super::PyWrapperKind::Callable);
        assert_eq!(handle.module_name, "math");
        assert_eq!(handle.func_name.as_deref(), Some("sqrt"));
        assert_eq!(handle.py_repr(), "PythonFunction(math.sqrt)");
        let class = decode_py_value(
            &json!({"t": "obj", "id": 8, "type": "type", "is_type": true, "callable": true}),
            &session,
            "python",
        )
        .unwrap();
        let Value::PyObject(class_handle) = class else {
            panic!("expected PyObject");
        };
        assert_eq!(class_handle.kind, super::PyWrapperKind::Class);
        assert_eq!(class_handle.py_repr(), "<PythonClassWrapper python.type>");
        let plain = decode_py_value(
            &json!({"t": "obj", "id": 9, "type": "module", "is_type": false, "callable": false}),
            &session,
            "math",
        )
        .unwrap();
        let Value::PyObject(plain_handle) = plain else {
            panic!("expected PyObject");
        };
        assert_eq!(plain_handle.kind, super::PyWrapperKind::Object);
        assert_eq!(plain_handle.py_repr(), "PythonObject(math.module)");
    }

    #[test]
    fn pybridge_py_type_name_matches_python() {
        assert_eq!(py_type_name(&Value::Null), "NoneType");
        assert_eq!(py_type_name(&Value::Bool(true)), "bool");
        assert_eq!(py_type_name(&Value::Int(1)), "int");
        assert_eq!(py_type_name(&Value::List(Rc::new(RefCell::new(Vec::new())))), "list");
        assert_eq!(py_type_name(&Value::Tuple(Vec::new())), "tuple");
        assert_eq!(
            py_type_name(&Value::Dict(Rc::new(RefCell::new(Vec::new())))),
            "dict"
        );
    }
}
