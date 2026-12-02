#!/usr/bin/env python3
"""Exercise an extracted portable package on its native OS, without build tools."""
import argparse
import ctypes
from contextlib import closing
import json
import math
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
import time
import sys
import traceback


def report_failure(kind, value, tb):
    message = "".join(traceback.format_exception(kind, value, tb))
    escaped = message.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")
    print(f"::error::{escaped}", flush=True)
    sys.__excepthook__(kind, value, tb)

sys.excepthook = report_failure

parser = argparse.ArgumentParser()
parser.add_argument('package', type=Path)
parser.add_argument('version')
args = parser.parse_args()
package = args.package.resolve()
windows = os.name == 'nt'
suffix = '.exe' if windows else ''
for name in ['ntk' + suffix, 'ntk-cli' + suffix,
             'ntk_sdk.dll' if windows else 'libntk_sdk.so',
             'sdk/include/ntk.h', 'sdk/schema/request-v1.json',
             'examples/studies/integrate.json', 'README.txt']:
    if not (package / name).is_file():
        raise RuntimeError(f'Missing portable payload: {name}')
# Hide developer toolchains. The application must run using only OS facilities.
environment = os.environ.copy()
environment['PATH'] = (os.path.join(os.environ['SystemRoot'], 'System32')
                       if windows else '/usr/bin:/bin')
for app in ['ntk', 'ntk-cli']:
    output = subprocess.check_output([str(package / (app + suffix)), '--version'],
                                     env=environment, text=True, timeout=30)
    if args.version not in output.split():
        raise RuntimeError(f'Unexpected version: {output}')
result = json.loads(subprocess.check_output([
    str(package / ('ntk-cli' + suffix)), 'root', '--method', 'brent',
    '--function', 'quadratic', '--lower', '0', '--upper', '2'],
    env=environment, text=True, timeout=30))
if abs(result['root'] - math.sqrt(2)) > 1e-10:
    raise RuntimeError(f'Incorrect root: {result}')
ctypes.CDLL(str(package / ('ntk_sdk.dll' if windows else 'libntk_sdk.so')))

def visible_window(pid):
    if not windows:
        output = subprocess.check_output(['xwininfo', '-root', '-tree'], text=True)
        return '"Numerical Toolkit"' in output
    user32 = ctypes.windll.user32
    found = []
    callback_type = ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
    @callback_type
    def callback(hwnd, unused):
        owner = ctypes.c_ulong()
        user32.GetWindowThreadProcessId(ctypes.c_void_p(hwnd), ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(ctypes.c_void_p(hwnd)):
            found.append(hwnd)
        return True
    user32.EnumWindows(callback, 0)
    return bool(found)

with tempfile.TemporaryDirectory(prefix='NTK проверка ') as workspace:
    log_path = Path(workspace) / 'gui.log'
    with log_path.open('w') as log:
        process = subprocess.Popen([str(package / ('ntk' + suffix)),
                                    '--workspace', workspace],
                                   env=environment, stdout=log, stderr=log)
        try:
            deadline = time.monotonic() + 45
            while time.monotonic() < deadline:
                if process.poll() is not None:
                    raise RuntimeError(f'GUI exited: {log_path.read_text()}')
                if visible_window(process.pid):
                    break
                time.sleep(0.5)
            else:
                raise RuntimeError(f'No visible GUI window: {log_path.read_text()}')
            time.sleep(3)
            if process.poll() is not None:
                raise RuntimeError(f'GUI failed: {log_path.read_text()}')
            db_path = Path(workspace) / 'experiments/ntk.sqlite3'
            if not db_path.is_file():
                raise RuntimeError('GUI did not create its workspace database')
            with closing(sqlite3.connect(db_path)) as db:
                if db.execute('pragma integrity_check').fetchone()[0] != 'ok':
                    raise RuntimeError('Invalid workspace database')
        finally:
            if process.poll() is None:
                process.terminate()
            process.wait(timeout=15)
print(f'PASS: {package.name}: version, payload, SDK load, sqrt(2), visible GUI, SQLite; no developer PATH')
