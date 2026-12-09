#!/usr/bin/env python3
"""Magziro Settings for Linux Magziro.

Sections: displays, audio, gaming, application store, backups, and system information.
"""
import subprocess
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from PyQt6.QtCore import QPointF, QRectF, QSize, Qt, QThread, QTimer, pyqtSignal
from PyQt6.QtGui import QColor, QFont, QIcon, QPainter, QPen, QPixmap
from PyQt6.QtWidgets import (
    QApplication, QCheckBox, QColorDialog, QComboBox, QDoubleSpinBox, QFileDialog,
    QFontComboBox, QFormLayout, QHBoxLayout, QLabel, QLineEdit, QListWidget,
    QListWidgetItem, QMainWindow, QMessageBox, QPlainTextEdit, QProgressBar, QPushButton,
    QScrollArea, QSlider, QSpinBox, QStackedWidget, QVBoxLayout, QWidget,
)

import settings

STYLE = """
QWidget { background: #131313; color: #e2e2e2; font-size: 14px; }
QListWidget#nav { background: #090909; border: none; min-width: 112px; }
QListWidget#nav::item { padding: 12px 16px; border-radius: 10px; }
QListWidget#nav::item:selected { background: #c6c6c6; color: #131313; }
QScrollArea { border: none; background: transparent; }
QScrollArea QWidget#qt_scrollarea_viewport { background: #131313; }
QPushButton { background: #202020; border: 1px solid #3a3a3a; border-radius: 10px; padding: 8px 16px; }
QPushButton:hover { background: #292929; }
QPushButton:disabled { color: #777; background: #151515; }
QSlider::groove:horizontal { height: 6px; background: #3a3a3a; border-radius: 3px; }
QSlider::handle:horizontal { background: #c6c6c6; width: 16px; margin: -6px 0; border-radius: 8px; }
QProgressBar { border: 1px solid #3a3a3a; border-radius: 8px; text-align: center; }
QProgressBar::chunk { background: #c6c6c6; border-radius: 8px; }
QPlainTextEdit, QListWidget, QLineEdit, QComboBox, QSpinBox, QDoubleSpinBox, QFontComboBox {
    border: 1px solid #222; border-radius: 10px; padding: 6px;
    background: #141414; color: #e2e2e2;
}
QLineEdit, QComboBox, QSpinBox, QDoubleSpinBox, QFontComboBox { border-radius: 8px; }
"""

def title(text: str) -> QLabel:
    label = QLabel(text)
    label.setStyleSheet("font-size: 22px; font-weight: bold;")
    return label


def hint(text: str) -> QLabel:
    label = QLabel(text)
    label.setWordWrap(True)
    label.setStyleSheet("color: #919191; font-size: 12px;")
    return label


class AudioPage(QWidget):
    """Select the active PulseAudio playback and microphone devices."""
    def __init__(self):
        super().__init__()
        lay = QVBoxLayout(self)
        lay.addWidget(title("Audio"))
        lay.addWidget(hint("Choose the default speakers and microphone. Changes apply immediately."))

        form = QFormLayout()
        self.output = QComboBox()
        output_row = QHBoxLayout()
        output_row.addWidget(self.output, 1)
        output_set = QPushButton("Set default output")
        output_set.clicked.connect(self.set_output)
        output_row.addWidget(output_set)
        form.addRow("Speakers / output", output_row)

        self.output_level = QSlider(Qt.Orientation.Horizontal)
        self.output_level.setRange(1, 100)
        self.output_level.sliderReleased.connect(self.set_output_volume)
        self.output_level_label = QLabel("—")
        output_level_row = QHBoxLayout()
        output_level_row.addWidget(self.output_level, 1)
        output_level_row.addWidget(self.output_level_label)
        form.addRow("Output volume (1–100)", output_level_row)

        self.microphone = QComboBox()
        input_row = QHBoxLayout()
        input_row.addWidget(self.microphone, 1)
        input_set = QPushButton("Set default microphone")
        input_set.clicked.connect(self.set_microphone)
        input_row.addWidget(input_set)
        form.addRow("Microphone / input", input_row)

        self.mic_level = QSlider(Qt.Orientation.Horizontal)
        self.mic_level.setRange(0, 150)
        self.mic_level.sliderReleased.connect(self.set_microphone_volume)
        self.mic_level_label = QLabel("—")
        level_row = QHBoxLayout()
        level_row.addWidget(self.mic_level, 1)
        level_row.addWidget(self.mic_level_label)
        form.addRow("Microphone level", level_row)
        lay.addLayout(form)

        row = QHBoxLayout()
        refresh = QPushButton("Refresh devices")
        refresh.clicked.connect(self.refresh)
        row.addWidget(refresh)
        self.mute = QPushButton("Mute microphone")
        self.mute.clicked.connect(self.toggle_mute)
        row.addWidget(self.mute)
        control = QPushButton("Open full audio controls")
        control.clicked.connect(self.open_controls)
        row.addWidget(control)
        lay.addLayout(row)

        self.status = QLabel()
        self.status.setWordWrap(True)
        lay.addWidget(self.status)
        lay.addStretch()
        self.refresh()

    @staticmethod
    def _list_devices(kind: str) -> tuple[list[tuple[str, str]], str]:
        rc, out, err = settings._run(["pactl", "list", "short", kind], timeout=8)
        if rc != 0:
            return [], (err or out).strip() or "PulseAudio is not responding."
        devices = []
        for line in out.splitlines():
            fields = line.split()
            if len(fields) < 2:
                continue
            name = fields[1]
            if kind == "sources" and name.endswith(".monitor"):
                continue
            devices.append((name, name.replace("_", " ").replace(".", " ")))
        return devices, ""

    @staticmethod
    def _select_default(combo: QComboBox, kind: str) -> None:
        rc, out, _ = settings._run(["pactl", "get-default-" + kind], timeout=5)
        default = out.strip() if rc == 0 else ""
        for index in range(combo.count()):
            if combo.itemData(index) == default:
                combo.setCurrentIndex(index)
                break

    def refresh(self):
        sinks, sink_error = self._list_devices("sinks")
        sources, source_error = self._list_devices("sources")
        for combo, devices in ((self.output, sinks), (self.microphone, sources)):
            combo.clear()
            for name, label in devices:
                combo.addItem(label, name)
            combo.setEnabled(bool(devices))
        self._select_default(self.output, "sink")
        self._select_default(self.microphone, "source")
        self._refresh_output_state()
        if sink_error or source_error:
            self.status.setText("Audio service unavailable: " + (sink_error or source_error) +
                                " Check that audio is enabled in the computer or VM settings.")
        elif not sinks or not sources:
            self.status.setText("No playback or microphone device detected. Connect a device and refresh.")
        else:
            self.status.setText(f"Found {len(sinks)} output device(s) and {len(sources)} microphone(s).")
            self._refresh_mic_state()

    def _set_default(self, kind: str, combo: QComboBox, label: str):
        name = combo.currentData()
        if not name:
            self.status.setText(f"No {label.lower()} device is available.")
            return
        rc, out, err = settings._run(["pactl", "set-default-" + kind, str(name)], timeout=8)
        self.status.setText(f"{label} set to {combo.currentText()}." if rc == 0
                            else (err or out).strip() or f"Could not set the {label.lower()}.")

    def set_output(self):
        self._set_default("sink", self.output, "Default output")
        self._refresh_output_state()

    def set_microphone(self):
        self._set_default("source", self.microphone, "Default microphone")

    def _refresh_output_state(self):
        name = self.output.currentData()
        if not name:
            self.output_level.setEnabled(False)
            self.output_level_label.setText("—")
            return
        self.output_level.setEnabled(True)
        rc, out, _ = settings._run(["pactl", "get-sink-volume", str(name)], timeout=5)
        match = re.search(r"(\d+)%", out)
        if rc == 0 and match:
            value = max(1, min(100, int(match.group(1))))
            self.output_level.blockSignals(True)
            self.output_level.setValue(value)
            self.output_level.blockSignals(False)
            self.output_level_label.setText(f"{value}%")

    def set_output_volume(self):
        name = self.output.currentData()
        if not name:
            return
        value = self.output_level.value()
        rc, out, err = settings._run(["pactl", "set-sink-volume", str(name), f"{value}%"], timeout=8)
        if rc == 0:
            self.output_level_label.setText(f"{value}%")
            self.status.setText("Output volume updated.")
        else:
            self.status.setText((err or out).strip() or "Could not set output volume.")

    def _refresh_mic_state(self):
        name = self.microphone.currentData()
        if not name:
            return
        rc, out, _ = settings._run(["pactl", "get-source-volume", str(name)], timeout=5)
        match = re.search(r"(\d+)%", out)
        if rc == 0 and match:
            value = max(0, min(150, int(match.group(1))))
            self.mic_level.blockSignals(True)
            self.mic_level.setValue(value)
            self.mic_level.blockSignals(False)
            self.mic_level_label.setText(f"{value}%")
        rc, out, _ = settings._run(["pactl", "get-source-mute", str(name)], timeout=5)
        self.mute.setText("Unmute microphone" if rc == 0 and "yes" in out.lower()
                          else "Mute microphone")

    def set_microphone_volume(self):
        name = self.microphone.currentData()
        if not name:
            return
        value = self.mic_level.value()
        rc, out, err = settings._run(["pactl", "set-source-volume", str(name), f"{value}%"], timeout=8)
        if rc == 0:
            self.mic_level_label.setText(f"{value}%")
            self.status.setText("Microphone level updated.")
        else:
            self.status.setText((err or out).strip() or "Could not set microphone level.")

    def toggle_mute(self):
        name = self.microphone.currentData()
        if not name:
            return
        rc, out, err = settings._run(["pactl", "set-source-mute", str(name), "toggle"], timeout=8)
        if rc == 0:
            self._refresh_mic_state()
            self.status.setText("Microphone mute changed.")
        else:
            self.status.setText((err or out).strip() or "Could not change microphone mute.")

    def open_controls(self):
        try:
            subprocess.Popen(["pavucontrol"])
        except FileNotFoundError:
            self.status.setText("pavucontrol is not installed.")


class MonitorCanvas(QWidget):
    """A small monitor layout diagram that supports drag and drop."""
    changed = pyqtSignal()

    def __init__(self):
        super().__init__()
        self.mons: list[dict] = []
        self.drag: dict | None = None
        self.drag_offset = QPointF(0, 0)
        self.setMinimumHeight(220)
        self.setStyleSheet("background: #111111; border: 1px solid #3a3a3a333; border-radius: 10px;")

    def set_monitors(self, mons: list[dict]) -> None:
        self.mons = mons
        self.update()

    def _bounds(self):
        if not self.mons:
            return 0, 0, 1, 1
        minx = min(m["x"] for m in self.mons)
        miny = min(m["y"] for m in self.mons)
        maxx = max(m["x"] + m["width"] for m in self.mons)
        maxy = max(m["y"] + m["height"] for m in self.mons)
        return minx, miny, max(1, maxx - minx), max(1, maxy - miny)

    def _map(self):
        minx, miny, w, h = self._bounds()
        scale = max(0.0001, min((self.width() - 24) / w, (self.height() - 24) / h))
        ox = (self.width() - w * scale) / 2 - minx * scale
        oy = (self.height() - h * scale) / 2 - miny * scale
        return scale, ox, oy

    def _rect(self, m):
        scale, ox, oy = self._map()
        return QRectF(m["x"] * scale + ox, m["y"] * scale + oy,
                      max(8, m["width"] * scale), max(8, m["height"] * scale))

    def _hit(self, pos):
        for m in reversed(self.mons):
            if self._rect(m).contains(pos):
                return m
        return None

    def paintEvent(self, _event):
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)
        painter.fillRect(self.rect(), QColor("#111111"))
        for m in self.mons:
            r = self._rect(m)
            active = bool(m.get("focused"))
            painter.setBrush(QColor("#7aa2f7" if active else "#292929"))
            painter.setPen(QPen(QColor("#ffffff"), 1.4))
            painter.drawRoundedRect(r, 8, 8)
            painter.setPen(QColor("#08101f" if active else "#dddddd"))
            font = QFont()
            font.setPixelSize(max(8, min(15, int(min(r.width() / 18, r.height() / 5)))))
            painter.setFont(font)
            lines = [painter.fontMetrics().elidedText(
                m["name"], Qt.TextElideMode.ElideRight, max(0, int(r.width() - 12)))]
            if r.width() >= 105 and r.height() >= 50:
                lines.append(f"{m['width']}x{m['height']}")
            if r.width() >= 160 and r.height() >= 76:
                lines.append(f"{settings._fmt_hz(m['refresh'])} Hz")
            painter.save()
            painter.setClipRect(r.adjusted(4, 3, -4, -3))
            painter.drawText(r.adjusted(4, 3, -4, -3), Qt.AlignmentFlag.AlignCenter,
                             "\n".join(lines))
            painter.restore()
        if not self.mons:
            painter.setPen(QColor("#777777"))
            painter.drawText(self.rect(), Qt.AlignmentFlag.AlignCenter,
                             "No monitors found (Hyprland must be running)")

    def mousePressEvent(self, event):
        m = self._hit(event.position())
        if m:
            self.drag = m
            self.drag_offset = event.position() - self._rect(m).topLeft()

    def mouseMoveEvent(self, event):
        if not self.drag:
            return
        scale, ox, oy = self._map()
        pos = event.position() - self.drag_offset
        self.drag["x"] = int((pos.x() - ox) / scale)
        self.drag["y"] = int((pos.y() - oy) / scale)
        self.update()

    def mouseReleaseEvent(self, _event):
        if self.drag:
            self.drag = None
            self.changed.emit()


class DisplayPage(QWidget):
    def __init__(self):
        super().__init__()
        self.mons: list[dict] = []
        lay = QVBoxLayout(self)
        lay.addWidget(title("Display"))
        lay.addWidget(hint("Drag monitors on the diagram, select orientation, refresh rate, and resolution. "
                           "Positions are saved in ~/.config/hypr/hypr-user.lua."))

        row = QHBoxLayout()
        self.monitor_combo = QComboBox()
        self.monitor_combo.currentIndexChanged.connect(self.load_monitor)
        row.addWidget(QLabel("Monitor"))
        row.addWidget(self.monitor_combo, 1)
        refresh = QPushButton("Refresh")
        refresh.clicked.connect(self.refresh)
        row.addWidget(refresh)
        wd = QPushButton("wdisplays (drag)")
        wd.clicked.connect(lambda: subprocess.Popen(["wdisplays"]))
        row.addWidget(wd)
        lay.addLayout(row)

        self.canvas = MonitorCanvas()
        self.canvas.changed.connect(self.sync_position)
        lay.addWidget(self.canvas, 1)

        form = QFormLayout()
        self.rotation_combo = QComboBox()
        for label, value in settings.ROTATIONS:
            self.rotation_combo.addItem(label, value)
        form.addRow("Orientation", self.rotation_combo)

        self.res_combo = QComboBox()
        self.res_combo.currentIndexChanged.connect(self.fill_hz)
        form.addRow("Resolution", self.res_combo)

        self.hz_combo = QComboBox()
        form.addRow("Refresh rate", self.hz_combo)

        self.scale = QDoubleSpinBox()
        self.scale.setRange(0.5, 3.0)
        self.scale.setSingleStep(0.25)
        self.scale.setValue(1.0)
        form.addRow("Scale", self.scale)

        pos_row = QHBoxLayout()
        self.x_spin = QSpinBox()
        self.x_spin.setRange(-20000, 20000)
        self.y_spin = QSpinBox()
        self.y_spin.setRange(-20000, 20000)
        pos_row.addWidget(QLabel("X"))
        pos_row.addWidget(self.x_spin)
        pos_row.addWidget(QLabel("Y"))
        pos_row.addWidget(self.y_spin)
        form.addRow("Position", pos_row)
        lay.addLayout(form)

        row2 = QHBoxLayout()
        apply_btn = QPushButton("Apply to monitor")
        apply_btn.clicked.connect(self.apply_monitor)
        row2.addWidget(apply_btn)
        layout_btn = QPushButton("Save layout")
        layout_btn.clicked.connect(self.apply_layout)
        row2.addWidget(layout_btn)
        reset = QPushButton("Best 16:9")
        reset.clicked.connect(self.auto_monitor)
        row2.addWidget(reset)
        lay.addLayout(row2)

        self.status = QLabel()
        self.status.setWordWrap(True)
        lay.addWidget(self.status)
        self.refresh()

    def refresh(self):
        self.mons = settings.monitors()
        self.canvas.set_monitors(self.mons)
        self.monitor_combo.blockSignals(True)
        self.monitor_combo.clear()
        for m in self.mons:
            self.monitor_combo.addItem(m["name"])
        if self.mons:
            idx = next((i for i, m in enumerate(self.mons) if m.get("focused")), 0)
            self.monitor_combo.setCurrentIndex(idx)
        self.monitor_combo.blockSignals(False)
        self.load_monitor()
        self.status.setText("" if self.mons else "Hyprland is not running or no monitors were found.")

    def current(self) -> dict | None:
        idx = self.monitor_combo.currentIndex()
        if 0 <= idx < len(self.mons):
            return self.mons[idx]
        return None

    def load_monitor(self, *_):
        m = self.current()
        if not m:
            return
        self.rotation_combo.blockSignals(True)
        self.rotation_combo.setCurrentIndex(max(0, next(
            (i for i, (_, v) in enumerate(settings.ROTATIONS) if v == m["transform"]), 0)))
        self.rotation_combo.blockSignals(False)

        self.scale.setValue(float(m["scale"]))
        self.x_spin.setValue(int(m["x"]))
        self.y_spin.setValue(int(m["y"]))

        self.res_combo.blockSignals(True)
        self.res_combo.clear()
        seen = set()
        for mode in m["modes"]:
            key = (mode["width"], mode["height"])
            if key not in seen:
                seen.add(key)
                self.res_combo.addItem(f"{mode['width']}x{mode['height']}", key)
        if not seen:
            self.res_combo.addItem(f"{m['width']}x{m['height']}", (m["width"], m["height"]))
        for i in range(self.res_combo.count()):
            if self.res_combo.itemData(i) == (m["width"], m["height"]):
                self.res_combo.setCurrentIndex(i)
                break
        self.res_combo.blockSignals(False)
        self.fill_hz()

    def fill_hz(self, *_):
        m = self.current()
        if not m:
            return
        res = self.res_combo.currentData()
        values = sorted({mode["hz"] for mode in m["modes"]
                         if res and (mode["width"], mode["height"]) == tuple(res)}, reverse=True)
        if not values:
            values = [m["refresh"]]
        self.hz_combo.clear()
        for hz in values:
            self.hz_combo.addItem(f"{settings._fmt_hz(hz)} Hz", float(hz))
        for i in range(self.hz_combo.count()):
            if abs(float(self.hz_combo.itemData(i)) - float(m["refresh"])) < 0.5:
                self.hz_combo.setCurrentIndex(i)
                break

    def _values(self):
        m = self.current()
        res = self.res_combo.currentData()
        hz = self.hz_combo.currentData()
        if not m or not res or hz is None:
            return None
        return (m, int(res[0]), int(res[1]), float(hz),
                self.x_spin.value(), self.y_spin.value(), float(self.scale.value()),
                int(self.rotation_combo.currentData()))

    def apply_monitor(self):
        values = self._values()
        if not values:
            self.status.setText("Refresh the monitor list first.")
            return
        name, w, h, hz, x, y, scale, transform = values
        ok, msg = settings.apply_monitor(name, w, h, hz, x, y, scale, transform)
        if ok:
            settings.save_monitor(name, w, h, hz, x, y, scale, transform)
            self.status.setText(f"Applied: {name} → {w}x{h} @ {settings._fmt_hz(hz)} Hz, "
                                f"position {x}x{y}, orientation {transform}. Saved.")
            QTimer.singleShot(400, self.refresh)
        else:
            self.status.setText(f"Hyprland error: {msg}")

    def sync_position(self):
        m = self.current()
        if m:
            self.x_spin.setValue(int(m["x"]))
            self.y_spin.setValue(int(m["y"]))

    def apply_layout(self):
        positions = [(m["name"], int(m["x"]), int(m["y"])) for m in self.canvas.mons]
        for m in self.canvas.mons:
            self.status.setText(f"Applying layout to {len(positions)} monitor(s)…")
            break
        errors = settings.apply_layout([dict(m) for m in self.canvas.mons])
        if errors:
            self.status.setText("Errors: " + "; ".join(errors))
        else:
            self.status.setText("Monitor layout applied and saved.")
            QTimer.singleShot(400, self.refresh)

    def auto_monitor(self):
        m = self.current()
        if not m:
            return
        modes = [mode for mode in m.get("modes", [])
                 if mode["width"] * 9 == mode["height"] * 16]
        if not modes:
            self.status.setText("This monitor does not report an available 16:9 mode.")
            return
        best = max(modes, key=lambda mode: (mode["width"] * mode["height"], mode["hz"]))
        values = (m["name"], best["width"], best["height"], best["hz"],
                  m["x"], m["y"], m["scale"], m["transform"])
        ok, msg = settings.apply_monitor(*values)
        if ok:
            settings.save_monitor(*values)
            self.status.setText(f"Applied and saved the best 16:9 mode: {best['label']}.")
        else:
            self.status.setText(f"Hyprland error: {msg}")
        QTimer.singleShot(400, self.refresh)


class GamingPage(QWidget):
    def __init__(self):
        super().__init__()
        self.lay = QVBoxLayout(self)
        self.lay.addWidget(title("Gaming and performance"))
        self.profile = QLabel()
        self.lay.addWidget(self.profile)
        self.status = QLabel()
        self.status.setWordWrap(True)
        self.lay.addWidget(self.status)

        self.lay.addWidget(hint(
            "Wine and Vulkan translation tools are included. Run games with "
            "game-performance %command% to enable the gaming profile and GameMode. "
            "ProtonUp-Qt can install Proton-GE for compatible launchers."))

        row = QHBoxLayout()
        for label, cmd in (("btop++", None),):
            b = QPushButton(label)
            b.clicked.connect(lambda _=False, c=cmd, n=label: self.launch(c, n))
            row.addWidget(b)
        self.lay.addLayout(row)

        self.lay.addWidget(hint("Performance profile (applies now and at startup):"))
        prow = QHBoxLayout()
        for label, profile in (("Gaming", "gaming"), ("Work", "work"),
                               ("Balanced", "balanced"),
                               ("Power saving", "powersave")):
            b = QPushButton(label)
            b.clicked.connect(lambda _=False, p=profile: self.optimize(p))
            prow.addWidget(b)
        self.lay.addLayout(prow)

        self.lay.addWidget(hint("Install or restore gaming tools (progress appears in the terminal):"))
        irow = QHBoxLayout()
        inst = QPushButton("Install gaming tools")
        inst.clicked.connect(lambda: settings.run_in_terminal(
            "sudo pacman -S --needed wine wine-mono wine-gecko winetricks "
            "gamemode lib32-gamemode gamescope mangohud lib32-mangohud "
            "lib32-mesa lib32-vkd3d lib32-vulkan-icd-loader power-profiles-daemon"))
        irow.addWidget(inst)
        proton = QPushButton("Install Proton-GE (ProtonUp-Qt)")
        proton.clicked.connect(lambda: self.launch(["protonup-qt"], "ProtonUp-Qt"))
        irow.addWidget(proton)
        self.lay.addLayout(irow)

        self.lay.addWidget(hint("Component status:"))
        self.tools = QLabel()
        self.tools.setWordWrap(True)
        self.tools.setTextInteractionFlags(Qt.TextInteractionFlag.TextSelectableByMouse)
        self.lay.addWidget(self.tools)
        self.lay.addStretch()
        self.refresh()

    def refresh(self):
        self.profile.setText(f"Current profile: <b>{settings.optimize_profile()}</b>")
        lines = []
        for pkg, label, ok in settings.gaming_status():
            lines.append(f"{'✔' if ok else '✘'} {label} <span style='color:#919191'>({pkg})</span>")
        self.tools.setText("<br>".join(lines))

    def launch(self, cmd, name):
        if name == "btop++":
            settings.run_in_terminal("btop")
            return
        if cmd:
            self._popen(cmd, name)

    def _popen(self, cmd, name):
        try:
            subprocess.Popen(cmd)
            self.status.setText(f"Started: {name}")
        except FileNotFoundError:
            self.status.setText(f"{name} is not installed. Use the install button above.")

    def optimize(self, profile):
        settings.apply_optimize(profile)
        self.status.setText(f"Applying the {profile} profile in a terminal.")
        QTimer.singleShot(1500, self.refresh)


class SearchWorker(QThread):
    done = pyqtSignal(list)

    def __init__(self, query: str):
        super().__init__()
        self.query = query

    def run(self):
        self.done.emit(settings.search_packages(self.query))


class StorePage(QWidget):
    def __init__(self):
        super().__init__()
        self.worker = None
        lay = QVBoxLayout(self)
        lay.addWidget(title("Magziro Store"))
        lay.addWidget(hint("40 curated apps across six categories, plus live search of Arch and AUR. "
                           "Installations open in a terminal."))
        self.category = QComboBox()
        self.category.addItems(settings.STORE_CATEGORIES)
        self.category.currentTextChanged.connect(self.show_catalog)
        lay.addWidget(self.category)
        row = QHBoxLayout()
        self.query = QLineEdit()
        self.query.setPlaceholderText("Search Arch and AUR packages…")
        self.query.returnPressed.connect(self.search)
        row.addWidget(self.query, 1)
        btn = QPushButton("Search")
        btn.clicked.connect(self.search)
        self.search_btn = btn
        row.addWidget(btn)
        lay.addLayout(row)

        self.status = QLabel()
        lay.addWidget(self.status)
        self.results = QListWidget()
        lay.addWidget(self.results, 1)
        row2 = QHBoxLayout()
        inst = QPushButton("Install selected")
        inst.clicked.connect(self.install)
        row2.addWidget(inst)
        clear = QPushButton("Clear")
        clear.clicked.connect(self.results.clear)
        row2.addWidget(clear)
        lay.addLayout(row2)
        self.show_catalog()

    def show_catalog(self, *_):
        self.show_results(settings.store_catalog(self.category.currentText()), curated=True)

    def search(self):
        q = self.query.text().strip()
        if not q or (self.worker and self.worker.isRunning()):
            return
        self.status.setText("Searching…")
        self.search_btn.setEnabled(False)
        self.worker = SearchWorker(q)
        self.worker.done.connect(self.show_results)
        self.worker.start()

    def show_results(self, results, curated=False):
        self.search_btn.setEnabled(True)
        self.results.clear()
        installed = settings.installed_set()
        for r in results:
            mark = "✔ " if r["name"] in installed else "  "
            label = r.get("app", r["name"])
            version = f"  {r['version']}" if r.get("version") else ""
            source = "AUR" if r["source"] == "aur" else "Arch"
            category = f" · {r['category']}" if r.get("category") else ""
            it = QListWidgetItem(f"{mark}{label}  {version}  [{source} · {r['name']}]{category} — {r['desc'][:110]}")
            it.setData(Qt.ItemDataRole.UserRole, r)
            self.results.addItem(it)
        if curated:
            self.status.setText(f"Showing {len(results)} curated apps. ✔ means already installed.")
        else:
            self.status.setText(f"Found {len(results)} packages. ✔ means already installed. "
                                "Select a package and choose Install selected.")

    def install(self):
        it = self.results.currentItem()
        if not it:
            return
        r = it.data(Qt.ItemDataRole.UserRole)
        cmd = settings.install_in_terminal(r["name"], r["source"])
        self.status.setText(f"Installing {r.get('app', r['name'])}: {cmd}")


class BackupPage(QWidget):
    def __init__(self):
        super().__init__()
        lay = QVBoxLayout(self)
        lay.addWidget(title("Backup"))
        lay.addWidget(hint("Backups are saved in ~/MagziroBackups as .tar.zst archives. "
                           "Close your browser before backing it up."))
        persistence = QLabel(
            "Your Noctalia settings, files, and browser data stay in /home after a restart. "
            "Choose items below and create a backup to move or restore them. Browser backups include "
            "cookies and web data, so store them securely.")
        persistence.setWordWrap(True)
        persistence.setStyleSheet("background: #20202a; border: 1px solid #4b4b5b; "
                                  "border-radius: 10px; padding: 10px; color: #e2e2e2;")
        lay.addWidget(persistence)

        self.boxes = {}
        for key, label in (("theme", "Noctalia theme and shell settings"),
                           ("configs", "Application settings (~/.config)"),
                           ("browser", "Browser cookies, sessions, and web data"),
                           ("files", "Documents, pictures, downloads, music, and videos"),
                           ("apps", "Installed application list (Arch + AUR)"),
                           ("all", "Entire /home (excluding caches)")):
            cb = QCheckBox(label)
            self.boxes[key] = cb
            lay.addWidget(cb)
        self.boxes["theme"].setChecked(True)
        self.boxes["configs"].setChecked(True)

        row = QHBoxLayout()
        create = QPushButton("Create backup")
        create.clicked.connect(self.create)
        row.addWidget(create)
        apps = QPushButton("Reinstall saved applications")
        apps.clicked.connect(self.restore_apps)
        row.addWidget(apps)
        restore = QPushButton("Restore selected")
        restore.clicked.connect(self.restore)
        row.addWidget(restore)
        open_dir = QPushButton("Open folder")
        open_dir.clicked.connect(settings.open_backup_dir)
        row.addWidget(open_dir)
        lay.addLayout(row)

        lay.addWidget(QLabel("Saved backups:"))
        self.list = QListWidget()
        lay.addWidget(self.list, 1)
        self.refresh()
        QTimer.singleShot(2000, self.refresh)

    def create(self):
        kinds = [k for k, cb in self.boxes.items() if cb.isChecked() and k != "all"]
        if "all" in [k for k, cb in self.boxes.items() if cb.isChecked()]:
            kinds = ["all"]
        if not kinds:
            QMessageBox.information(self, "Magziro", "Choose what to back up.")
            return
        settings.create_backup(kinds)
        QTimer.singleShot(2500, self.refresh)

    def refresh(self):
        self.list.clear()
        for p in settings.list_backups():
            try:
                size = p.stat().st_size / (1024 * 1024)
            except OSError:
                size = 0
            it = QListWidgetItem(f"{p.name}  ({size:.0f} MB)")
            it.setData(Qt.ItemDataRole.UserRole, str(p))
            self.list.addItem(it)

    def restore(self):
        it = self.list.currentItem()
        if not it:
            return
        path = Path(it.data(Qt.ItemDataRole.UserRole))
        if QMessageBox.question(self, "Restore backup",
                                f"Restore data from\n{path}\nto your home folder? "
                                "Files with matching names will be replaced.") != QMessageBox.StandardButton.Yes:
            return
        settings.restore_backup(path)

    def restore_apps(self):
        if QMessageBox.question(
                self, "Restore applications",
                "Reinstall applications from the saved list using the official "
                "Arch repositories and AUR?",
                QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.No,
                QMessageBox.StandardButton.No) == QMessageBox.StandardButton.Yes:
            settings.restore_apps()


class SystemPage(QWidget):
    def __init__(self):
        super().__init__()
        lay = QVBoxLayout(self)
        lay.addWidget(title("System"))
        self.info = QLabel()
        self.info.setWordWrap(True)
        self.info.setTextInteractionFlags(Qt.TextInteractionFlag.TextSelectableByMouse)
        lay.addWidget(self.info)
        self.ram = QProgressBar()
        lay.addWidget(self.ram)
        self.updates = QPlainTextEdit()
        self.updates.setReadOnly(True)
        lay.addWidget(self.updates)
        row = QHBoxLayout()
        b1 = QPushButton("Check for updates")
        b1.clicked.connect(self.check)
        b2 = QPushButton("Update system (Kitty)")
        b2.clicked.connect(lambda: subprocess.Popen(["kitty", "-e", "sudo", "pacman", "-Syu"]))
        b3 = QPushButton("btop++")
        b3.clicked.connect(lambda: settings.run_in_terminal("btop"))
        row.addWidget(b1)
        row.addWidget(b2)
        row.addWidget(b3)
        lay.addLayout(row)
        self.refresh()

    def refresh(self):
        i = settings.system_info()
        self.info.setText(f"<b>{i['version']}</b><br>Kernel: {i['kernel']}<br>CPU: {i['cpu']}<br>"
                          f"GPU: {i['gpu']}<br>Memory: {i['ram']}")
        self.ram.setValue(int(i["ram_pct"]))

    def check(self):
        self.updates.setPlainText("Checking…")
        QApplication.processEvents()
        out = settings.check_updates()
        self.updates.setPlainText(out or "System is up to date.")


PAGES = [
    ("display", "Display"),
    ("audio", "Audio"),
    ("gaming", "Gaming"),
    ("store", "Store"),
    ("backup", "Backup"),
    ("system", "System"),
]


class Main(QMainWindow):
    def __init__(self, first_run: bool, page: str = ""):
        super().__init__()
        self.setWindowTitle("Magziro Settings")
        screen = QApplication.primaryScreen()
        if screen:
            available = screen.availableGeometry()
            width = min(1600, max(560, int(available.width() * 0.9)))
            height = min(1000, max(380, int(available.height() * 0.9)))
            width = min(width, available.width())
            height = min(height, available.height())
            self.resize(width, height)
            self.move(available.center() - self.rect().center())
        else:
            self.resize(1040, 700)
        root = QWidget()
        lay = QHBoxLayout(root)
        lay.setContentsMargins(8, 8, 8, 8)
        lay.setSpacing(8)
        nav = QListWidget()
        nav.setObjectName("nav")
        nav.setMinimumWidth(112)
        nav.setMaximumWidth(220)
        stack = QStackedWidget()

        self.page_factories = {
            "display": DisplayPage,
            "audio": AudioPage,
            "gaming": GamingPage,
            "store": StorePage,
            "backup": BackupPage,
            "system": SystemPage,
        }
        self.page_widgets = {}
        self.index = {}
        for i, (key, label) in enumerate(PAGES):
            nav.addItem(label)
            stack.addWidget(QWidget())
            self.index[key] = i

        def show_page(index: int):
            if index < 0 or index >= len(PAGES):
                return
            key = PAGES[index][0]
            if key not in self.page_widgets:
                page_scroll = QScrollArea()
                page_scroll.setWidgetResizable(True)
                page_scroll.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAsNeeded)
                page_scroll.setVerticalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAsNeeded)
                page_scroll.setWidget(self.page_factories[key]())
                placeholder = stack.widget(index)
                stack.removeWidget(placeholder)
                placeholder.deleteLater()
                stack.insertWidget(index, page_scroll)
                self.page_widgets[key] = page_scroll
            stack.setCurrentIndex(index)

        nav.currentRowChanged.connect(show_page)
        nav.setCurrentRow(self.index.get(page, 0))
        lay.addWidget(nav)
        lay.addWidget(stack, 1)
        self.setCentralWidget(root)
        if first_run:
            QMessageBox.information(
                self, "Linux Magziro",
                "Welcome to Linux Magziro!\n\n"
                "Configure your monitors and audio, install applications, enable performance profiles, "
                "and back up your files. Settings and files in /home "
                "are kept after a restart.")


def _page_arg() -> str:
    argv = sys.argv
    if "--page" in argv:
        i = argv.index("--page")
        if i + 1 < len(argv):
            return argv[i + 1]
    for a in argv:
        if a.startswith("--page="):
            return a.split("=", 1)[1]
    return ""


def main() -> int:
    app = QApplication(sys.argv)
    app.setStyleSheet(STYLE)
    w = Main("--first-run" in sys.argv, _page_arg())
    w.show()
    return app.exec()


if __name__ == "__main__":
    sys.exit(main())
