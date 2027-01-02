"""Says where a program of these checks broke. Windows writes down what it was doing, and this finds the names of that."""
import collections
import ctypes
import os
import pathlib
import struct
import tempfile
import winreg

FOLDER = pathlib.Path(tempfile.gettempdir()) / "broken"
KEY = r"SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps"
THREADS, MODULES, WHERE = 3, 4, 6
LINES = 0x10


def listen(program="OddSnap.exe"):
    """From now on. Only on GitHub's machines: it changes a setting of the whole computer."""
    if not os.environ.get("GITHUB_ACTIONS"):
        return
    FOLDER.mkdir(exist_ok=True)
    with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE, rf"{KEY}\{program}", 0, winreg.KEY_WRITE) as key:
        winreg.SetValueEx(key, "DumpFolder", 0, winreg.REG_EXPAND_SZ, str(FOLDER))
        winreg.SetValueEx(key, "DumpCount", 0, winreg.REG_DWORD, 5)
        # With all that is on the stacks.
        winreg.SetValueEx(key, "DumpType", 0, winreg.REG_DWORD, 1)


def newest():
    files = sorted(FOLDER.glob("*.dmp"), key=lambda file: file.stat().st_mtime) if FOLDER.is_dir() else []
    return files[-1] if files else None


class Symbol(ctypes.Structure):
    _fields_ = [("size", ctypes.c_ulong), ("kind", ctypes.c_ulong), ("reserved", ctypes.c_ulonglong * 2), ("index", ctypes.c_ulong), ("length", ctypes.c_ulong),
                ("module", ctypes.c_ulonglong), ("flags", ctypes.c_ulong), ("value", ctypes.c_ulonglong), ("address", ctypes.c_ulonglong), ("register", ctypes.c_ulong),
                ("scope", ctypes.c_ulong), ("tag", ctypes.c_ulong), ("name_length", ctypes.c_ulong), ("most", ctypes.c_ulong), ("name", ctypes.c_wchar * 1000)]


class Line(ctypes.Structure):
    _fields_ = [("size", ctypes.c_ulong), ("key", ctypes.c_void_p), ("line", ctypes.c_ulong), ("file", ctypes.c_wchar_p), ("address", ctypes.c_ulonglong)]


class Names:
    def __init__(self, modules, asks=False):
        self.modules, self.process, self.known = modules, ctypes.c_void_p(0x4F64), {}
        # The one of the tools for developers can ask Microsoft for the names of what belongs to Windows.
        tools = pathlib.Path("C:/Program Files (x86)/Windows Kits/10/Debuggers/x64")
        self.knows_windows = asks and bool(os.environ.get("GITHUB_ACTIONS")) and (tools / "symsrv.dll").is_file()
        where = ["C:\\built"] if os.path.isdir("C:/built") else []
        if self.knows_windows:
            os.add_dll_directory(str(tools))
            where.append("srv*C:\\symbols*https://msdl.microsoft.com/download/symbols")
        self.help = ctypes.WinDLL(str(tools / "dbghelp.dll") if self.knows_windows else "dbghelp")
        self.help.SymSetOptions(0x2 | 0x4 | LINES)  # names without what the linker adds, and each only when it is needed
        self.help.SymInitializeW(self.process, ";".join(where) or None, False)
        self.help.SymLoadModuleExW.restype = ctypes.c_ulonglong
        self.help.SymLoadModuleExW.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_wchar_p, ctypes.c_wchar_p, ctypes.c_ulonglong, ctypes.c_ulong, ctypes.c_void_p, ctypes.c_ulong]
        self.help.SymFromAddrW.argtypes = [ctypes.c_void_p, ctypes.c_ulonglong, ctypes.c_void_p, ctypes.c_void_p]
        self.help.SymGetLineFromAddrW64.argtypes = [ctypes.c_void_p, ctypes.c_ulonglong, ctypes.c_void_p, ctypes.c_void_p]
        for start, size, file in modules:
            # Its names are beside the copy that was built.
            other = pathlib.Path("C:/built") / pathlib.PureWindowsPath(file).name
            file = str(other) if other.is_file() else file
            self.help.SymLoadModuleExW(self.process, None, file, None, start, size, None, 0)

    def of(self, address):
        """None when it lies in no program. Data that only looks like a place in one is left out where that can be told."""
        if address in self.known:
            return self.known[address]
        self.known[address] = said = self.look(address)
        return said

    def look(self, address):
        module = next(((start, file) for start, size, file in self.modules if start <= address < start + size), None)
        if module is None:
            return None
        symbol, off = Symbol(size=88, most=999), ctypes.c_ulonglong()
        if not self.help.SymFromAddrW(self.process, address - 1, ctypes.byref(off), ctypes.byref(symbol)):
            return f"{pathlib.PureWindowsPath(module[1]).name}+{address - module[0]:x}"
        name, short = symbol.name, pathlib.PureWindowsPath(module[1]).name
        line, more = Line(size=ctypes.sizeof(Line)), ctypes.c_ulong()
        if self.help.SymGetLineFromAddrW64(self.process, address - 1, ctypes.byref(more), ctypes.byref(line)) and line.file:
            return f"{name} ({pathlib.PureWindowsPath(line.file).name}:{line.line})"
        # Without its own names only what it offers to others is known, and far away from that it is something else.
        return f"{short}!{name}+{off.value:x}" if off.value < 0x400 or self.knows_windows else f"{short}+{address - module[0]:x}"


def now(process):
    """What a program does that still runs. Only its first thread, the one with the windows."""
    FOLDER.mkdir(exist_ok=True)
    file, kernel = FOLDER / "now.mdmp", ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.OpenProcess.restype = kernel.CreateFileW.restype = ctypes.c_void_p
    kernel.CreateFileW.argtypes = [ctypes.c_wchar_p, ctypes.c_ulong, ctypes.c_ulong, ctypes.c_void_p, ctypes.c_ulong, ctypes.c_ulong, ctypes.c_void_p]
    kernel.CloseHandle.argtypes = [ctypes.c_void_p]
    write = ctypes.WinDLL("dbghelp", use_last_error=True).MiniDumpWriteDump
    write.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_void_p, ctypes.c_ulong, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p]
    opened, to = kernel.OpenProcess(0x1F0FFF, False, process), kernel.CreateFileW(str(file), 0x40000000, 0, None, 2, 0x80, None)
    worked = write(opened, process, to, 0, None, None, None)
    why = ctypes.get_last_error()
    kernel.CloseHandle(to), kernel.CloseHandle(opened)
    said = read(file, is_first=True) if worked else f"no picture of it: {why & 0xFFFFFFFF:08X}"
    file.unlink(missing_ok=True)
    return said


def read(file, most=70, is_first=False):
    """What was on the stack of the thread that broke, or of all when none did: the last call first, then what is there most often."""
    data = pathlib.Path(file).read_bytes()
    count, place = struct.unpack_from("<II", data, 8)
    streams = {}
    for n in range(count):
        kind, size, at = struct.unpack_from("<III", data, place + 12 * n)
        streams[kind] = at
    modules, at = [], streams[MODULES]
    for n in range(struct.unpack_from("<I", data, at)[0]):
        start, size, _, _, name = struct.unpack_from("<QIIII", data, at + 4 + 108 * n)
        length = struct.unpack_from("<I", data, name)[0]
        modules.append((start, size, data[name + 4:name + 4 + length].decode("utf-16-le")))
    names, said = Names(modules, asks=WHERE in streams), []
    if names.knows_windows:
        said.append("with the names of Windows")
    broken, top = None, 0
    if WHERE in streams:
        broken, _, code, _, _, address = struct.unpack_from("<IIIIQQ", data, streams[WHERE])
        # Below this is only what Windows did after it broke.
        top = struct.unpack_from("<Q", data, struct.unpack_from("<I", data, streams[WHERE] + 164)[0] + 0x98)[0]
        said.append(f"{code:08X} in {names.of(address + 1)}, thread {broken}")
    at = streams[THREADS]
    for n in range(struct.unpack_from("<I", data, at)[0]):
        number, _, _, _, _, start, size, place = struct.unpack_from("<IIIIQQII", data, at + 4 + 48 * n)
        if broken not in (None, number) or is_first and n:
            continue
        stack = struct.unpack_from(f"<{size // 8}Q", data, place)
        if start <= top < start + size:
            stack = stack[(top - start) // 8:]
        calls = [name for name in map(names.of, stack) if name]
        said.append(f"thread {number}: {size // 1024} KB of stack, {len(calls)} calls")
        said += [f"  {name}" for name in calls[:most]]
        if len(calls) > most:
            said.append("the first ones:")
            said += [f"  {name}" for name in calls[-most // 2:]]
            said.append("most often:")
            said += [f"  {times} x {name}" for name, times in collections.Counter(calls).most_common(25)]
    return "\n".join(said)
