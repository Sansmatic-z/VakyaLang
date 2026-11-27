# वाक् भाषा — native VM का पायथन सत्र चालक
# VakyaLang — Python session driver for the native VM's पायथन_* bridge.
#
# The native VM (native/vakvm-rs) spawns this script once per VM run (lazily,
# on the first पायथन_* call) and speaks JSON lines over stdin/stdout. It
# reproduces the value and error contract of runtime/stdlib/py_bridge.py:
#
#   पायथन_आयात("math")            → wrapped module (objects stay opaque ids)
#   math.sqrt(१६)                 → getattr then call op on the handle
#   पायथन_चलाओ(code[, globals])  → exec into a (fresh or provided) dict,
#                                   returned as an OPAQUE wrapper — never
#                                   converted, so ग.code reads keep working
#   पायथन_मूल्यांकन(expr)         → eval in the driver's own globals (the
#                                   reference bridge evals in py_bridge's
#                                   module scope — NOT exec's globals)
#
# Error strings mirror py_bridge exactly, because Vak try/except binds
# str(e) and the differential corpus compares them byte for byte:
#   import:    "Cannot import module 'X': …" (ImportError) /
#              "Error importing 'X': …" (anything else)
#   getattr:   "Attribute 'X' not found in <module>" (PythonObjectWrapper) /
#              "Attribute 'X' not found" (WrappedCallable) /
#              "Error accessing 'X': …"
#   call:      "Error in <module>.<name>: …" (WrappedCallable) /
#              "Error calling <module>: …" (PythonObjectWrapper) /
#              "Object <module> is not callable" /
#              "Error creating <cls>: …" (PythonClassWrapper)
#   exec/eval: "Error executing Python code: …" / "Error evaluating 'X': …"
#
# Raw AttributeErrors (private names, missing attrs on wrappers without a
# __getattr__) are reported with error_kind="attribute_error": the
# reference VM's ATTR_GET opcode swallows them and re-raises
# "Object has no attribute '<name>'", which the VM rebuilds itself.
#
# The exec/eval consent gate lives on the VM side (VAK_ALLOW_PYTHON_EXEC=1),
# mirroring py_bridge._require_python_exec_consent — the driver never sees
# gated ops.
#
# Documented divergences (same class as Python-vs-Python across runs):
# - Python ints beyond 64 bits are rejected by the native VM (i64).
# - str()/repr() of WrappedCallable / PythonClassWrapper would show a
#   memory address in Python; the native VM renders a stable form.
# - Values with no Python-side representation (Vak functions, canvases, …)
#   decode to an empty tuple — the reference VM's convert_to_python passes
#   them through raw, where Python typically fails on them the same way.
# - Wrapper attribute caching (math.sqrt == math.sqrt is True in the
#   reference VM because the wrapper is cached; the native VM mints a fresh
#   handle per access, and equality compares false).

import importlib
import json
import math
import sys


class Driver:
    def __init__(self):
        self.objects = {}  # id -> live Python object
        self.next_id = 1

    # ── value encoding (mirror of convert_to_vak) ──────────────────────────

    def store(self, value):
        obj_id = self.next_id
        self.next_id += 1
        self.objects[obj_id] = value
        return obj_id

    def obj_payload(self, value, obj_id):
        callable_ = callable(value)
        is_type = isinstance(value, type)
        return {
            "t": "obj",
            "id": obj_id,
            "type": type(value).__name__,
            "is_type": is_type,
            "callable": callable_,
            # WrappedCallable.__name__ (getattr(func, '__name__', 'unknown')).
            "name": getattr(value, "__name__", None)
            if callable_ and not is_type
            else None,
        }

    def encode(self, value):
        if value is None:
            return {"t": "none"}
        if isinstance(value, bool):
            return {"t": "bool", "v": value}
        if isinstance(value, int):
            return {"t": "int", "v": value}
        if isinstance(value, float):
            if math.isfinite(value):
                return {"t": "float", "v": value}
            # JSON cannot carry NaN/Infinity; ship a reconstructable tag.
            return {"t": "float_str", "v": repr(value)}
        if isinstance(value, str):
            return {"t": "str", "v": value}
        if isinstance(value, (list, tuple)):
            # convert_to_vak maps both to Vak lists.
            return {"t": "list", "v": [self.encode(item) for item in value]}
        if isinstance(value, dict):
            return {
                "t": "dict",
                "v": [[self.encode(k), self.encode(v)] for k, v in value.items()],
            }
        return self.obj_payload(value, self.store(value))

    def encode_opaque(self, value):
        """Encode as an object handle even for dicts (पायथन_चलाओ returns a
        wrapper of the globals dict, never the converted dict)."""
        return self.obj_payload(value, self.store(value))

    def decode(self, encoded):
        kind = encoded.get("t")
        if kind == "none":
            return None
        if kind == "bool":
            return bool(encoded["v"])
        if kind == "int":
            return int(encoded["v"])
        if kind == "float":
            return float(encoded["v"])
        if kind == "float_str":
            return float(encoded["v"])
        if kind == "str":
            return str(encoded["v"])
        if kind == "list":
            return [self.decode(item) for item in encoded["v"]]
        if kind == "tuple":
            return tuple(self.decode(item) for item in encoded["v"])
        if kind == "dict":
            return {
                self.decode(key): self.decode(value)
                for key, value in encoded["v"]
            }
        if kind == "obj":
            obj_id = encoded["id"]
            if obj_id not in self.objects:
                raise KeyError(f"unknown object id {obj_id}")
            return self.objects[obj_id]
        if kind == "unsupported":
            # convert_to_python passes raw Vak values through; on the Python
            # side those are tuples/objects that Python generally cannot
            # call. An empty tuple reproduces the common failure shape.
            return ()
        raise ValueError(f"unknown encoded kind {kind!r}")

    # ── ops ────────────────────────────────────────────────────────────────

    def op_import(self, request):
        module_name = request["module"]
        try:
            module = importlib.import_module(module_name)
        except ImportError as error:
            return {
                "ok": False,
                "error": f"Cannot import module '{module_name}': {error}",
            }
        except Exception as error:  # noqa: BLE001 - mirror py_bridge catch-all
            return {"ok": False, "error": f"Error importing '{module_name}': {error}"}
        return {"ok": True, "value": self.encode(module)}

    def op_getattr(self, request):
        name = request["name"]
        module = request.get("module", "python")
        kind = request.get("kind", "object")
        # py_bridge checks private names before touching the object.
        if kind == "object" and name.startswith("_"):
            return {
                "ok": False,
                "error_kind": "attribute_error",
                "error": f"Cannot access private attribute: {name}",
            }
        if kind == "callable" and name in (
            "_func",
            "_module_name",
            "__name__",
            "__class__",
        ):
            return {
                "ok": False,
                "error_kind": "attribute_error",
                "error": name,
            }
        try:
            obj = self.decode({"t": "obj", "id": request["id"]})
        except KeyError as error:
            return {"ok": False, "error": str(error)}
        try:
            attr = getattr(obj, name)
        except AttributeError:
            if kind == "callable":
                # WrappedCallable.__getattr__: bare Exception, no module.
                return {
                    "ok": False,
                    "error": f"Attribute '{name}' not found",
                }
            # Plain wrappers convert AttributeError into PythonBridgeError.
            return {
                "ok": False,
                "error": f"Attribute '{name}' not found in {module}",
            }
        except Exception as error:  # noqa: BLE001
            if kind == "callable":
                # WrappedCallable.__getattr__ has no catch-all: other
                # exceptions propagate raw (str(e) only).
                return {"ok": False, "error": str(error)}
            return {
                "ok": False,
                "error": f"Error accessing '{name}': {error}",
            }
        return {"ok": True, "value": self.encode(attr)}

    def op_call(self, request):
        kind = request.get("kind", "object")
        module = request.get("module", "python")
        name = request.get("name", "unknown")
        try:
            obj = self.decode({"t": "obj", "id": request["id"]})
            args = [self.decode(item) for item in request.get("args", [])]
            kwargs = {
                key: self.decode(value)
                for key, value in request.get("kwargs", [])
            }
        except (KeyError, ValueError) as error:
            return {"ok": False, "error": str(error)}
        if kind == "class":
            # PythonClassWrapper.__call__ → instantiate.
            try:
                instance = obj(*args, **kwargs)
            except Exception as error:  # noqa: BLE001
                return {
                    "ok": False,
                    "error": f"Error creating {type(obj).__name__}: {error}",
                }
            return {"ok": True, "value": self.encode(instance)}
        if kind == "object" and not callable(obj):
            return {
                "ok": False,
                "error": f"Object {module} is not callable",
            }
        try:
            result = obj(*args, **kwargs)
        except Exception as error:  # noqa: BLE001
            if kind == "callable":
                return {
                    "ok": False,
                    "error": f"Error in {module}.{name}: {error}",
                }
            return {
                "ok": False,
                "error": f"Error calling {module}: {error}",
            }
        return {"ok": True, "value": self.encode(result)}

    def op_str(self, request):
        try:
            obj = self.decode({"t": "obj", "id": request["id"]})
        except KeyError as error:
            return {"ok": False, "error": str(error)}
        return {"ok": True, "value": {"t": "str", "v": str(obj)}}

    def op_exec(self, request):
        code = request["code"]
        globals_id = request.get("globals")
        if globals_id is None:
            # py_bridge: each ungated exec without an explicit globals dict
            # runs in a fresh dict (state does NOT persist across calls).
            globals_dict = {}
        else:
            candidate = self.objects.get(globals_id)
            if not isinstance(candidate, dict):
                return {
                    "ok": False,
                    "error": "Error executing Python code: "
                    f"globals must be a dict, not {type(candidate).__name__}",
                }
            globals_dict = candidate
        try:
            exec(code, globals_dict)  # noqa: S102 - consent-gated upstream
        except Exception as error:  # noqa: BLE001
            return {
                "ok": False,
                "error": f"Error executing Python code: {error}",
            }
        return {"ok": True, "value": self.encode_opaque(globals_dict)}

    def op_eval(self, request):
        expression = request["expr"]
        try:
            result = eval(expression)  # noqa: S307 - consent-gated upstream
        except Exception as error:  # noqa: BLE001
            return {
                "ok": False,
                "error": f"Error evaluating '{expression}': {error}",
            }
        return {"ok": True, "value": self.encode(result)}

    OPS = {
        "import": op_import,
        "getattr": op_getattr,
        "call": op_call,
        "str": op_str,
        "exec": op_exec,
        "eval": op_eval,
    }


def main():
    driver = Driver()
    output = sys.stdout
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            request = json.loads(line)
        except json.JSONDecodeError as error:
            response = {"ok": False, "error": f"bad request json: {error}"}
            output.write(json.dumps(response, ensure_ascii=False) + "\n")
            output.flush()
            continue
        request_id = request.get("id")
        handler = Driver.OPS.get(request.get("op"))
        if handler is None:
            response = {
                "id": request_id,
                "ok": False,
                "error": f"unknown op {request.get('op')!r}",
            }
        else:
            try:
                response = handler(driver, request)
            except Exception as error:  # noqa: BLE001 - driver must not die
                response = {"ok": False, "error": f"driver error: {error}"}
            response["id"] = request_id
        output.write(json.dumps(response, ensure_ascii=False) + "\n")
        output.flush()


if __name__ == "__main__":
    main()
