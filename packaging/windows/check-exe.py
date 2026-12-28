"""Check a built rustomnia.exe: its processor, that it is a window program with the icon and manifest inside,
and that it needs no Visual C++ runtime. Usage: python check-exe.py <exe> <x86_64|arm64>"""

import ctypes
import struct
import sys

path, arch = sys.argv[1], sys.argv[2]
with open(path, "rb") as f:
    data = f.read()

pe = struct.unpack_from("<I", data, 0x3C)[0]
machine = struct.unpack_from("<H", data, pe + 4)[0]
subsystem = struct.unpack_from("<H", data, pe + 24 + 68)[0]
problems = []
if machine != {"x86_64": 0x8664, "arm64": 0xAA64}[arch]:
    problems.append(f"built for machine type {machine:#x}, not {arch}")
if subsystem != 2:
    problems.append(f"subsystem {subsystem}: it would open a console window")
if b"vcruntime140" in data.lower():
    problems.append("needs the Visual C++ runtime")

kernel32 = ctypes.WinDLL("kernel32")
kernel32.LoadLibraryExW.restype = ctypes.c_void_p
kernel32.LoadLibraryExW.argtypes = [ctypes.c_wchar_p, ctypes.c_void_p, ctypes.c_uint32]
kernel32.FindResourceW.restype = ctypes.c_void_p
kernel32.FindResourceW.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p]
module = kernel32.LoadLibraryExW(path, None, 0x22)  # as data and resources only
for name, kind in (("icon", 14), ("manifest", 24)):
    if not kernel32.FindResourceW(module, 1, kind):
        problems.append(f"has no {name}")

for problem in problems:
    print(f"::error::{path}: {problem}")
print(f"{path}: {len(data)} bytes, {arch}" if not problems else "failed")
sys.exit(1 if problems else 0)
