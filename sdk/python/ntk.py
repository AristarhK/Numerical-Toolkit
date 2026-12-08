"""NTK ABI v1 bindings for Python 3.8+ using only the standard library."""
import ctypes
import json
import os
from pathlib import Path


class NtkError(Exception):
    """NTK returned an error with a stable machine-readable code."""

    def __init__(self, code, message):
        super().__init__(message)
        self.code = code


class Toolkit:
    def __init__(self, library=None):
        if library is None:
            filename = "ntk_sdk.dll" if os.name == "nt" else "libntk_sdk.so"
            library = Path(__file__).resolve().parents[2] / filename
        self._lib = ctypes.CDLL(str(Path(library).resolve()))
        self._lib.ntk_abi_version.argtypes = []
        self._lib.ntk_abi_version.restype = ctypes.c_uint32
        if self._lib.ntk_abi_version() != 1:
            raise RuntimeError("NTK ABI version 1 required")
        self._lib.ntk_execute_v1.argtypes = [ctypes.c_char_p, ctypes.c_size_t]
        self._lib.ntk_execute_v1.restype = ctypes.c_void_p
        self._lib.ntk_free_v1.argtypes = [ctypes.c_void_p]
        self._lib.ntk_free_v1.restype = None

    def execute(self, request):
        """Execute a versioned request and return its result or raise NtkError."""
        data = json.dumps(request, ensure_ascii=False, allow_nan=False).encode("utf-8")
        ptr = self._lib.ntk_execute_v1(data, len(data))
        if not ptr:
            raise RuntimeError("NTK returned an empty pointer")
        try:
            reply = json.loads(ctypes.string_at(ptr))
        finally:
            self._lib.ntk_free_v1(ptr)
        if not reply["ok"]:
            raise NtkError(**reply["error"])
        return reply["result"]

    def study(self, job, *, workspace=None, profile=None):
        """Return the completion flag and the same numerical report as ntk-cli study."""
        request = {"version": 1, "op": "study", "job": job}
        if workspace is not None:
            request["workspace"] = os.fspath(workspace)
        if profile is not None:
            request["profile"] = os.fspath(profile)
        return self.execute(request)

    def approx(self, x, functions, **options):
        """Fit one or more named columns. Returns models, scores and sampled curves."""
        columns = {name: list(values) for name, values in functions.items()}
        if "units" not in options:
            options["units"] = {name: name[:-1].rsplit("[", 1)[1].strip()
                                for name in columns if name.endswith("]") and "[" in name}
        return self.study(dict(kind="curve_fit", x=list(x), functions=columns, **options))["report"]["report"]

    def root_start(self, method, bounds, *, options=None):
        request = {"version": 1, "op": "root_start", "method": method, "bounds": bounds}
        if options is not None:
            request["options"] = options
        return self.execute(request)

    def root_tell(self, state, x, value):
        return self.execute({"version": 1, "op": "root_tell", "state": state,
                             "x": x, "value": value})
