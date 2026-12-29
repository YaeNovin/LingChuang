"""可选宿主基准入口；需要 Python 3，仅使用标准库，不参与正式构建。"""
from pathlib import Path
import binascii
import ctypes
import json
import os
import struct
import subprocess
import time
import zlib


def png_fixture(path):
    """逐行生成有效 8192 灰度 PNG，不创建整图像素缓冲。"""
    compressor = zlib.compressobj()
    row = b"\0" + bytes([102]) * 8192
    parts = [compressor.compress(row) for _ in range(8192)]
    parts.append(compressor.flush())

    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data
                + struct.pack(">I", binascii.crc32(kind + data) & 0xffffffff))

    path.write_bytes(b"\x89PNG\r\n\x1a\n"
                     + chunk(b"IHDR", struct.pack(">IIBBBBB", 8192, 8192, 8, 0, 0, 0, 0))
                     + chunk(b"IDAT", b"".join(parts)) + chunk(b"IEND", b""))


def measure(executable, fixture, root):
    process = subprocess.Popen([str(executable), str(fixture)], cwd=root,
                               stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    peak = None
    handle = None
    if os.name == "nt":
        from ctypes import wintypes

        class Counters(ctypes.Structure):
            _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
                (name, ctypes.c_size_t) for name in [
                    "peak_working_set", "working_set", "paged_peak", "paged",
                    "nonpaged_peak", "nonpaged", "pagefile", "pagefile_peak"]]

        kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
        kernel.OpenProcess.restype = wintypes.HANDLE
        kernel.CloseHandle.argtypes = [wintypes.HANDLE]
        psapi = ctypes.WinDLL("psapi", use_last_error=True)
        psapi.GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(Counters), wintypes.DWORD]
        handle = kernel.OpenProcess(0x0400 | 0x0010, False, process.pid)

    try:
        while process.poll() is None:
            if handle:
                value = Counters()
                value.cb = ctypes.sizeof(value)
                if psapi.GetProcessMemoryInfo(handle, ctypes.byref(value), value.cb):
                    peak = max(peak or 0, value.peak_working_set)
            time.sleep(0.02)
        output, error = process.communicate()
    finally:
        if handle:
            kernel.CloseHandle(handle)
    if process.returncode:
        raise RuntimeError(error.decode("utf-8", errors="replace"))
    result = json.loads(output)
    result["process_peak_working_set_bytes"] = peak
    result["memory_scope"] = "Windows PeakWorkingSetSize polled every 20ms; entire benchmark including corpus creation, excludes compilation; not Android or total system memory"
    result["measured_at"] = time.strftime("%Y-%m-%dT%H:%M:%S%z")
    return result


def main():
    root = Path(__file__).resolve().parents[2]
    reports = root / "build/reports"
    reports.mkdir(parents=True, exist_ok=True)
    subprocess.run(["cargo", "build", "-p", "lingchuang-store", "--example",
                    "fourth_batch_benchmark", "--release", "--locked", "--offline"],
                   cwd=root, check=True)
    fixture = reports / "atlas-8192.png"
    png_fixture(fixture)
    executable = root / "build/rust/release/examples" / ("fourth_batch_benchmark.exe" if os.name == "nt" else "fourth_batch_benchmark")
    result = measure(executable, fixture, root)
    target = reports / "fourth-batch-performance.json"
    target.write_text(json.dumps(result, ensure_ascii=False, indent=2), encoding="utf-8")
    print(target)


if __name__ == "__main__":
    main()
