"""Mide CPU, GPU, memoria y fotogramas por segundo de vttvBox en Windows (HU-110).

  python scripts/medir.py <vttvbox.exe> <carpeta de medios> [--datos carpeta] [--veces 3] [--fuente 2]
  python scripts/medir.py <vttvbox.exe> <carpeta de medios> --preparar

Abre la aplicación con datos aparte, nunca con los de la persona, y sin sonido. La primera vez hace
falta `--preparar`: se crea un perfil y se instala http://127.0.0.1:8765/prueba/manifest.json.
Los medios salen de `experiments/test-addon/make-media.sh`. `--fuente` es la posición, desde 1, del
vídeo en «Elegir fuente»; la tabla dice cuál se abrió. Cada toma parte de una copia de los datos, para que lo visto en una no
cambie la siguiente. La ventana va al monitor secundario, si lo hay. CPU en % de un núcleo.
"""

import argparse
import ctypes
import os
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from ctypes import wintypes
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SECONDS = 6
DOWN, ENTER, F = 0x28, 0x0D, 0x46
MINIMIZE, RESTORE = 7, 4  # sin activar la ventana


class Times(ctypes.Structure):
    _fields_ = [(name, wintypes.FILETIME) for name in ("made", "ended", "kernel", "user")]


class Memory(ctypes.Structure):
    _fields_ = [("size", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
        (name, ctypes.c_size_t)
        for name in ("peak", "working", "a", "b", "c", "d", "pagefile", "peak_pagefile")
    ]


def powershell(script):
    command = ["powershell", "-NoProfile", "-Command", script]
    return subprocess.run(command, capture_output=True, text=True).stdout.strip()


def frames_logged(text):
    """Suma los fotogramas anotados por la aplicación, que escribe con colores."""
    plain = re.sub(r"\x1b\[[0-9;]*m", "", text)
    return sum(int(n) for n in re.findall(r"fotogramas frames=(\d+)", plain))


class App:
    def __init__(self, exe, data):
        self.user, self.kernel = ctypes.windll.user32, ctypes.windll.kernel32
        self.user.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
        env = dict(os.environ, VTTVBOX_TEST_SILENT="1", VTTVBOX_TEST_FRAMES="1")
        env.pop("TMDB_API_KEY", None)
        for key, folder in dict(LOCALAPPDATA="local", APPDATA="roaming", TEMP="tmp", TMP="tmp").items():
            (data / folder).mkdir(parents=True, exist_ok=True)
            env[key] = str(data / folder)
        self.log = data / "medir.log"
        with open(self.log, "wb") as log:
            self.process = subprocess.Popen([exe], cwd=data, env=env, stdout=log, stderr=log)
        self.handle = wintypes.HANDLE(int(self.process._handle))
        for _ in range(100):
            time.sleep(0.2)
            if window := self.find():
                break
        else:
            self.close()
            sys.exit("La ventana no se abrió.")
        self.window = window
        left = self.user.GetSystemMetrics(0) if self.user.GetSystemMetrics(80) > 1 else 0
        self.user.SetWindowPos(window, None, left + 10, 10, 1600, 900, 0x14)

    def find(self):
        found = []

        @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
        def visit(window, _):
            pid = wintypes.DWORD()
            self.user.GetWindowThreadProcessId(window, ctypes.byref(pid))
            titled = self.user.GetWindowTextLengthW(window)
            if pid.value == self.process.pid and titled and self.user.IsWindowVisible(window):
                found.append(window)
            return True

        self.user.EnumWindows(visit, 0)
        return found[0] if found else None

    def key(self, code):
        scan = self.user.MapVirtualKeyW(code, 0) | (0x100 if code == DOWN else 0)
        self.user.PostMessageW(self.window, 0x100, code, 1 | scan << 16)
        time.sleep(0.05)
        self.user.PostMessageW(self.window, 0x101, code, ctypes.c_long(0xC0000001 | scan << 16).value)
        time.sleep(0.4)

    def scroll(self):
        area = wintypes.RECT()
        self.user.GetWindowRect(self.window, ctypes.byref(area))
        at = ((area.top + area.bottom) // 2) << 16 | (area.left + area.right) // 2
        end = time.time() + SECONDS
        while time.time() < end:
            for step in [-120] * 12 + [120] * 12:
                self.user.PostMessageW(self.window, 0x20A, ctypes.c_long(step << 16).value, at)
                time.sleep(0.06)

    def cpu(self):
        times = Times()
        fields = [ctypes.byref(getattr(times, name)) for name, _ in Times._fields_]
        self.kernel.GetProcessTimes(self.handle, *fields)
        parts = (times.kernel, times.user)
        return sum(p.dwHighDateTime << 32 | p.dwLowDateTime for p in parts) / 1e7

    def measure(self, action=None):
        """Mide mientras `action` ocurre: CPU, dibujo y decodificación de GPU, memoria y fotogramas."""
        skip, cpu, start = self.log.stat().st_size, self.cpu(), time.time()
        worker = threading.Thread(target=action or (lambda: None), daemon=True)
        worker.start()
        counter = rf"\GPU Engine(pid_{self.process.pid}_*)\Utilization Percentage"
        gpu = powershell(
            f"$s=(Get-Counter '{counter}' -SampleInterval 1 -MaxSamples {SECONDS} -EA SilentlyContinue)"
            ".CounterSamples; foreach($e in 'engtype_3d','engtype_videodecode'){"
            f"[int](10*($s|? InstanceName -like \"*$e\"|measure CookedValue -Sum).Sum/{SECONDS})}}"
        ).split()
        elapsed, cpu = time.time() - start, self.cpu() - cpu
        memory = Memory(size=ctypes.sizeof(Memory))
        self.kernel.K32GetProcessMemoryInfo(self.handle, ctypes.byref(memory), memory.size)
        with open(self.log, "rb") as log:
            log.seek(skip)
            frames = frames_logged(log.read().decode("utf-8", "replace"))
        used = 100 * cpu / elapsed
        draw, decode = (int(value) / 10 for value in gpu)
        worker.join()
        return used, draw, decode, memory.working / 2**20, frames / elapsed

    def refresh_rate(self):
        class Mode(ctypes.Structure):
            _fields_ = [("head", ctypes.c_byte * 184), ("hertz", wintypes.DWORD), ("tail", ctypes.c_byte * 32)]

        class Monitor(ctypes.Structure):
            _fields_ = [("size", wintypes.DWORD), ("rects", wintypes.RECT * 2), ("flags", wintypes.DWORD), ("name", wintypes.WCHAR * 32)]

        self.user.MonitorFromWindow.restype = wintypes.HMONITOR
        monitor = Monitor(size=ctypes.sizeof(Monitor))
        self.user.GetMonitorInfoW(wintypes.HMONITOR(self.user.MonitorFromWindow(self.window, 2)), ctypes.byref(monitor))
        mode = Mode()
        ctypes.c_ushort.from_buffer(mode.head, 68).value = 220
        self.user.EnumDisplaySettingsW(monitor.name, -1, ctypes.byref(mode))
        return mode.hertz

    def close(self):
        self.process.terminate()
        self.process.wait()


def once(exe, data, source, served):
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as copy:
        shutil.copytree(data, copy, dirs_exist_ok=True)
        return play(App(exe, Path(copy)), source, served)


def play(app, source, served):
    try:
        hertz = app.refresh_rate()
        time.sleep(3)
        app.key(ENTER)  # primer perfil
        time.sleep(7)
        result = {"En reposo, en Inicio": app.measure()}
        result["Al desplazar Inicio"] = app.measure(app.scroll)
        app.user.ShowWindow(app.window, MINIMIZE)
        time.sleep(2)
        result["Minimizada"] = app.measure()
        app.user.ShowWindow(app.window, RESTORE)
        time.sleep(2)
        result["Al cargar una ficha"] = app.measure(lambda: app.key(ENTER))
        for _ in range(source):
            app.key(DOWN)
        before = served.stat().st_size
        app.key(ENTER)
        time.sleep(5)
        opened = re.search(rb"/media/([\w./-]+\.(?:mkv|mp4|m3u8))", served.read_bytes()[before:])
        if not opened:
            sys.exit("El vídeo no se abrió. Repite con --preparar y comprueba el perfil y el addon.")
        result["Vídeo en ventana"] = app.measure()
        # Por composición la interfaz casi no dibuja: ahí cuenta el aviso del reproductor.
        if not result["Vídeo en ventana"][-1] and "vídeo por la tarjeta gráfica" not in app.log.read_text("utf-8", "replace"):
            sys.exit(f"El vídeo {opened[1].decode()} se pidió pero no se ve.")
        app.key(F)
        time.sleep(3)
        result["Vídeo a pantalla completa"] = app.measure()
        return hertz, result, opened[1].decode()
    finally:
        app.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("exe", type=lambda path: str(Path(path).resolve()))
    parser.add_argument("medios")
    parser.add_argument("--datos", type=Path, default=Path(tempfile.gettempdir()) / "vttvbox-medir")
    parser.add_argument("--veces", type=int, default=3)
    parser.add_argument("--fuente", type=int, default=2)
    parser.add_argument("--preparar", action="store_true")
    args = parser.parse_args()
    data = args.datos.resolve()
    if data == Path(os.environ["LOCALAPPDATA"]).resolve():
        sys.exit("Esa es la carpeta de datos reales: elige otra.")
    if not args.preparar and not list(data.glob("local/*/*.db")):
        sys.exit("Faltan los datos de prueba: ejecuta antes la misma orden con --preparar.")
    data.mkdir(parents=True, exist_ok=True)
    served = data / "servidor.log"
    addon = [sys.executable, str(ROOT / "experiments/test-addon/serve.py"), args.medios]
    with open(served, "wb") as log:
        server = subprocess.Popen(addon, stdout=log, stderr=log)
    try:
        if args.preparar:
            print("Crea un perfil, instala http://127.0.0.1:8765/prueba/manifest.json y cierra la ventana.")
            App(args.exe, data).process.wait()
            return
        rounds = [once(args.exe, data, args.fuente, served) for _ in range(args.veces)]
    finally:
        server.terminate()
    if len(videos := {video for *_, video in rounds}) > 1:
        sys.exit(f"Las tomas abrieron vídeos distintos: {', '.join(sorted(videos))}. Repite la medida.")
    machine = powershell("(Get-CimInstance Win32_Processor).Name; (Get-CimInstance Win32_VideoController).Name").splitlines()
    print(f"Equipo: {', '.join(name.strip() for name in machine)}. Monitor a {rounds[0][0]} Hz. {args.veces} tomas de {SECONDS} s. Vídeo: {rounds[0][2]}.\n")
    print("| Escena | CPU | GPU, dibujo | GPU, decodificación | Memoria | Dibujos por segundo |\n| --- | --- | --- | --- | --- | --- |")
    for scene in rounds[0][1]:
        cells = []
        for column, unit in zip(zip(*(result[scene] for _, result, _ in rounds)), (" %", " %", " %", " MB", "")):
            cells.append(f"{statistics.median(column):.0f}{unit} ({min(column):.0f} a {max(column):.0f})")
        print(f"| {scene} | {' | '.join(cells)} |")


if __name__ == "__main__":
    assert frames_logged("\x1b[2mvttvbox::app\x1b[0m\x1b[2m:\x1b[0m fotogramas \x1b[3mframes\x1b[0m\x1b[2m=\x1b[0m18\n otra") == 18
    main()
