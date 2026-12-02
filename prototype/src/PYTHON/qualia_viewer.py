import time
from dataclasses import dataclass
from pathlib import Path
from typing import Optional, Tuple

import msgpack
import numpy as np
import zmq
import vispy

# On newer macOS/Pyglet setups the context is often a core profile; GLSL 120 shaders
# (used by VisPy's GL2 shaders) may fail to compile. Prefer the GLFW backend when
# available; it tends to provide a more compatible OpenGL context on macOS.
try:
    vispy.use(app="glfw", gl="gl2")
except Exception:
    vispy.use(app="pyglet", gl="gl2")

from vispy import app, scene
from vispy.geometry import Rect


NEON = np.array(
    [
        [0.00, 1.00, 0.80],  # cyan
        [1.00, 0.20, 0.90],  # magenta
        [0.30, 1.00, 0.20],  # green
        [1.00, 0.90, 0.10],  # yellow
        [1.00, 0.35, 0.10],  # orange
        [0.55, 0.40, 1.00],  # violet
        [0.15, 0.55, 1.00],  # blue
        [1.00, 0.15, 0.15],  # red
    ],
    dtype=np.float32,
)


@dataclass
class FieldFrame:
    step: int
    t_sec: float
    dims: tuple[int, int, int]
    spacing: float
    a: np.ndarray  # (n,)
    q: np.ndarray  # (n,)


def decode_field(payload: bytes) -> FieldFrame:
    obj = msgpack.unpackb(payload, raw=False)
    step = int(obj["step"])
    t_sec = float(obj["t_sec"])
    dims = tuple(int(x) for x in obj["dims"])
    spacing = float(obj["spacing"])
    nodes = obj["nodes"]
    a = np.fromiter((float(n["a"]) for n in nodes), dtype=np.float32, count=len(nodes))
    q = np.fromiter((int(n["q"]) for n in nodes), dtype=np.uint8, count=len(nodes))
    return FieldFrame(step=step, t_sec=t_sec, dims=dims, spacing=spacing, a=a, q=q)


def make_positions(dims: tuple[int, int, int], spacing: float) -> np.ndarray:
    nx, ny, nz = dims
    n = nx * ny * nz
    idx = np.arange(n, dtype=np.int32)
    x = idx % nx
    y = (idx // nx) % ny
    z = idx // (nx * ny)
    pos = np.stack([x, y, z], axis=1).astype(np.float32) * float(spacing)
    # center for nicer camera defaults
    pos -= pos.mean(axis=0, keepdims=True)
    return pos


def _load_synthetic_npz(path: str) -> Tuple[float, np.ndarray, Optional[np.ndarray]]:
    """
    Returns:
      sample_rate_hz: float
      v6: (N, 6) float32
      a:  (N,) float32 amplitude in [0.01,0.99] or None
    """
    p = Path(path).expanduser().resolve()
    data = np.load(p, allow_pickle=False)
    v6 = np.asarray(data["v6"], dtype=np.float32)
    if v6.ndim != 2 or v6.shape[1] != 6:
        raise ValueError(f"expected v6 shape (N,6), got {v6.shape}")
    if "sample_rate_hz" in data:
        sr = float(np.asarray(data["sample_rate_hz"]).reshape(-1)[0])
    else:
        sr = 10.0
    a = None
    if "a" in data:
        a0 = np.asarray(data["a"], dtype=np.float32).reshape(-1)
        if a0.shape[0] == v6.shape[0]:
            a = a0
    return sr, v6, a


def _v6_to_rgba(v6: np.ndarray) -> np.ndarray:
    """
    Map last 3 dims of v6 (q0,q1,q2 in [-1,1]) to RGB, with alpha from magnitude.
    v6: (N,6)
    returns rgba: (N,4) float32 in [0,1]
    """
    qual = np.asarray(v6[:, 3:6], dtype=np.float32)
    rgb = (qual * 0.5 + 0.5).clip(0.0, 1.0)
    mag = np.linalg.norm(qual, axis=1)
    alpha = (0.15 + 0.85 * (mag / (mag.max() + 1e-6)) ** 0.75).clip(0.05, 1.0)
    return np.concatenate([rgb, alpha[:, None]], axis=1).astype(np.float32)


def _add_xyz_axis(parent, length: float = 1.0, width: float = 2.0) -> None:
    """
    Add an XYZ axis visual to a VisPy scene node.
    Uses built-in XYZAxis when available; otherwise draws 3 colored lines + labels.
    """
    try:
        scene.visuals.XYZAxis(parent=parent)
        return
    except Exception:
        pass

    origin = np.array([[0.0, 0.0, 0.0]], dtype=np.float32)
    x = np.array([[length, 0.0, 0.0]], dtype=np.float32)
    y = np.array([[0.0, length, 0.0]], dtype=np.float32)
    z = np.array([[0.0, 0.0, length]], dtype=np.float32)

    def line(p0, p1, color):
        pts = np.concatenate([p0, p1], axis=0)
        scene.visuals.Line(pos=pts, color=color, width=width, parent=parent, method="gl")

    line(origin, x, (1.0, 0.2, 0.2, 0.9))  # X red
    line(origin, y, (0.2, 1.0, 0.2, 0.9))  # Y green
    line(origin, z, (0.2, 0.6, 1.0, 0.9))  # Z blue

    scene.visuals.Text("X", color=(1.0, 0.2, 0.2, 0.95), font_size=10, pos=(length, 0.0, 0.0), parent=parent)
    scene.visuals.Text("Y", color=(0.2, 1.0, 0.2, 0.95), font_size=10, pos=(0.0, length, 0.0), parent=parent)
    scene.visuals.Text("Z", color=(0.2, 0.6, 1.0, 0.95), font_size=10, pos=(0.0, 0.0, length), parent=parent)


def _add_orientation_widget(
    canvas: scene.SceneCanvas,
    main_camera: scene.cameras.TurntableCamera,
    size_px: int = 110,
    pad_px: int = 14,
) -> scene.widgets.ViewBox:
    """
    Add a small, sticky XYZ orientation legend in the top-right corner.
    The widget is screen-space (does not move with the main 3D scene),
    but its mini-camera tracks the main camera's azimuth/elevation.
    """
    vb = scene.widgets.ViewBox(parent=canvas.scene, border_color=None, bgcolor=(0, 0, 0, 0))
    vb.camera = scene.cameras.TurntableCamera(
        fov=0,
        distance=2.6,
        elevation=float(getattr(main_camera, "elevation", 0.0)),
        azimuth=float(getattr(main_camera, "azimuth", 0.0)),
    )
    vb.camera.interactive = False

    # Draw axis inside the widget
    _add_xyz_axis(vb.scene, length=1.0, width=2.0)

    def layout(_evt=None):
        w, h = canvas.size
        s = int(size_px)
        pad = int(pad_px)
        # Widget rect uses (left, bottom, width, height)
        vb.rect = Rect(w - s - pad, h - s - pad, s, s)

    canvas.events.resize.connect(layout)
    layout()
    return vb


def _build_cube_grid_segments(
    min_xyz: np.ndarray,
    max_xyz: np.ndarray,
    step: float,
) -> np.ndarray:
    """
    Build 3D cube-grid line segments (connect='segments') covering [min_xyz, max_xyz].

    Returns:
      pos: (M,3) float32 where each pair of points is a segment.
    """
    step = float(step)
    if step <= 0.0:
        raise ValueError("step must be > 0")

    mn = np.asarray(min_xyz, dtype=np.float32).reshape(3)
    mx = np.asarray(max_xyz, dtype=np.float32).reshape(3)

    # Ensure ordering
    mn, mx = np.minimum(mn, mx), np.maximum(mn, mx)

    def ticks(a: float, b: float) -> np.ndarray:
        # Include endpoints + interior ticks at 'step' spacing.
        if b - a < 1e-6:
            return np.array([a, b], dtype=np.float32)
        start = np.floor(a / step) * step
        end = np.ceil(b / step) * step
        vals = np.arange(start, end + 0.5 * step, step, dtype=np.float32)
        # Clamp to [a,b] and include exact endpoints.
        vals = vals[(vals >= a - 1e-6) & (vals <= b + 1e-6)]
        vals = np.unique(np.concatenate([vals, np.array([a, b], dtype=np.float32)]))
        return vals.astype(np.float32)

    xs = ticks(float(mn[0]), float(mx[0]))
    ys = ticks(float(mn[1]), float(mx[1]))
    zs = ticks(float(mn[2]), float(mx[2]))

    segs = []

    # X-parallel lines for each (y,z)
    for y in ys:
        for z in zs:
            segs.append((mn[0], y, z, mx[0], y, z))

    # Y-parallel lines for each (x,z)
    for x in xs:
        for z in zs:
            segs.append((x, mn[1], z, x, mx[1], z))

    # Z-parallel lines for each (x,y)
    for x in xs:
        for y in ys:
            segs.append((x, y, mn[2], x, y, mx[2]))

    pos = np.asarray(segs, dtype=np.float32).reshape(-1, 3)
    return pos


def _size_from_amplitude_steps(a: np.ndarray, base_size: float = 3.0) -> np.ndarray:
    """
    Convert amplitude (0..1) into marker size using 1.5× steps per 0.1 amplitude.

    steps = floor(a / 0.1) in [0..9]
    size  = base_size * (1.5 ** steps)
    """
    amp = np.asarray(a, dtype=np.float32).clip(0.0, 0.999)
    steps = np.floor(amp / 0.1).astype(np.int32)
    steps = steps.clip(0, 9)
    mult = (1.5 ** steps).astype(np.float32)
    size = float(base_size) * mult
    # Keep sizes sane for screen-space markers
    return size.clip(1.0, 140.0).astype(np.float32)


class QualiaViewer(scene.SceneCanvas):
    def __init__(
        self,
        sub_addr: Optional[str],
        amp_threshold: float = 0.02,
        max_points: int = 24000,
        synthetic_path: Optional[str] = None,
        synthetic_trail: int = 120,
        orbit_dps: float = 3.0,
    ):
        scene.SceneCanvas.__init__(
            self,
            title="Qualia Field (WavePSI / Ca-Gate)",
            keys="interactive",
            size=(1280, 800),
            bgcolor="#06070a",
        )
        self.unfreeze()
        self._thr = float(amp_threshold)
        self._max = int(max_points)

        self._synthetic_v6 = None
        self._synthetic_a = None
        self._synthetic_sr = None
        self._synthetic_start = None
        self._synthetic_trail = int(max(1, synthetic_trail))
        self._synthetic_idx_last = -1

        if synthetic_path is None:
            if sub_addr is None:
                raise ValueError("sub_addr is required when not using --synthetic")
            self._ctx = zmq.Context.instance()
            self._sub = self._ctx.socket(zmq.SUB)
            self._sub.connect(sub_addr)
            self._sub.setsockopt(zmq.SUBSCRIBE, b"field")

            self._last_payload = None
            self._last_step = -1
            self._pos = None
        else:
            self._synthetic_sr, self._synthetic_v6, self._synthetic_a = _load_synthetic_npz(synthetic_path)

        # VisPy scene
        self._view = self.central_widget.add_view()
        self._view.camera = scene.cameras.TurntableCamera(
            fov=45,
            distance=3.2,
            elevation=25,
            azimuth=35,
        )
        self._orbit_dps = float(orbit_dps)
        self._orbit_enabled = self._orbit_dps > 0.0
        self._orbit_start = time.time()
        self._orbit_base_azimuth = float(getattr(self._view.camera, "azimuth", 0.0))

        self._markers = scene.visuals.Markers(parent=self._view.scene)
        self._text = scene.visuals.Text(
            "waiting for stream…",
            color="#9FFFE6",
            font_size=14,
            pos=(12, 24),
            parent=self.scene,
        )

        # subtle cyberpunk grid
        scene.visuals.GridLines(color=(0.10, 0.80, 0.70, 0.10), parent=self._view.scene)
        self._cube_grid = None
        self._orient_widget = _add_orientation_widget(self, self._view.camera, size_px=110, pad_px=14)

        # Synthetic mode: create a 3D cube grid that covers the full dataset bounds.
        if self._synthetic_v6 is not None:
            v6_all = self._synthetic_v6
            mn = v6_all[:, 0:3].min(axis=0)
            mx = v6_all[:, 0:3].max(axis=0)
            size = float(np.max(mx - mn))
            step = max(size / 10.0, 1e-3)  # ~10 "ticks" across the largest axis
            pos = _build_cube_grid_segments(mn, mx, step=step)
            # Thin 1px lines, alpha=0.10.
            self._cube_grid = scene.visuals.Line(
                pos=pos,
                color=(0.10, 0.80, 0.70, 0.10),
                width=1.0,
                connect="segments",
                parent=self._view.scene,
                method="gl",
            )

        self._timer = app.Timer(interval=1 / 60, connect=self.on_timer, start=True)
        self.show()

    def on_timer(self, _event):
        if self._orbit_enabled:
            elapsed = float(time.time() - self._orbit_start)
            # Slow orbit around Z axis (TurntableCamera azimuth is in degrees).
            self._view.camera.azimuth = (self._orbit_base_azimuth + self._orbit_dps * elapsed) % 360.0

        # Keep orientation legend synced to main camera
        if getattr(self, "_orient_widget", None) is not None:
            try:
                self._orient_widget.camera.azimuth = float(self._view.camera.azimuth)
                self._orient_widget.camera.elevation = float(self._view.camera.elevation)
            except Exception:
                pass

        if self._synthetic_v6 is not None:
            self._render_synthetic()
            self.update()
            return

        # Drain socket, keep latest payload
        while True:
            try:
                topic, payload = self._sub.recv_multipart(flags=zmq.NOBLOCK)
                if topic == b"field":
                    self._last_payload = payload
            except zmq.Again:
                break

        if self._last_payload is None:
            self.update()
            return

        frame = decode_field(self._last_payload)
        if frame.step == self._last_step:
            self.update()
            return
        self._last_step = frame.step

        if self._pos is None or tuple(frame.dims) != tuple(getattr(self, "_dims", ())):
            self._dims = frame.dims
            self._pos = make_positions(frame.dims, frame.spacing)

            # Create/update 3D cube grid aligned to voxel ticks (every 10 ticks).
            # Positions are centered, so bounds are symmetric.
            nx, ny, nz = frame.dims
            half = np.array(
                [
                    (float(nx) - 1.0) * float(frame.spacing) * 0.5,
                    (float(ny) - 1.0) * float(frame.spacing) * 0.5,
                    (float(nz) - 1.0) * float(frame.spacing) * 0.5,
                ],
                dtype=np.float32,
            )
            mn = -half
            mx = half
            step = max(10.0 * float(frame.spacing), 1e-6)
            pos = _build_cube_grid_segments(mn, mx, step=step)
            if self._cube_grid is None:
                self._cube_grid = scene.visuals.Line(
                    pos=pos,
                    color=(0.10, 0.80, 0.70, 0.10),
                    width=1.0,
                    connect="segments",
                    parent=self._view.scene,
                    method="gl",
                )
            else:
                self._cube_grid.set_data(pos=pos)

        # Attention-like render aperture (viewer-side)
        mask = frame.a >= self._thr
        idx = np.flatnonzero(mask)
        if idx.size == 0:
            self._markers.set_data(np.zeros((0, 3), dtype=np.float32))
            self._text.text = f"step {frame.step}  t={frame.t_sec:.2f}s  (no active points)"
            self.update()
            return

        if idx.size > self._max:
            # keep brightest points
            a_sel = frame.a[idx]
            keep = np.argpartition(a_sel, -self._max)[-self._max :]
            idx = idx[keep]

        pos = self._pos[idx]
        a = frame.a[idx]
        q = frame.q[idx].astype(np.int32)

        base = NEON[q % NEON.shape[0]]
        alpha = np.clip(a / (a.max() + 1e-6), 0.05, 1.0) ** 0.75
        rgba = np.concatenate([base, alpha[:, None]], axis=1).astype(np.float32)

        # Size from amplitude: 1.5× per 0.1 of amplitude.
        size = _size_from_amplitude_steps(a, base_size=3.0)
        self._markers.set_data(pos, face_color=rgba, edge_width=0.0, size=size)

        self._text.text = f"step {frame.step}  t={frame.t_sec:.2f}s  points={idx.size}  thr={self._thr:.3f}"
        self.update()

    def _render_synthetic(self) -> None:
        v6 = self._synthetic_v6
        sr = float(self._synthetic_sr)
        if v6 is None or v6.shape[0] == 0:
            self._markers.set_data(np.zeros((0, 3), dtype=np.float32))
            self._text.text = "synthetic: empty dataset"
            return

        if self._synthetic_start is None:
            self._synthetic_start = time.time()

        elapsed = float(time.time() - self._synthetic_start)
        idx = int(elapsed * sr) % int(v6.shape[0])

        if idx == self._synthetic_idx_last:
            return
        self._synthetic_idx_last = idx

        # Show a short trailing window so motion is visible.
        n = int(v6.shape[0])
        k = min(self._synthetic_trail, n)
        start = (idx - k + 1) % n
        if start <= idx:
            window = v6[start : idx + 1]
            a_window = None if self._synthetic_a is None else self._synthetic_a[start : idx + 1]
        else:
            window = np.concatenate([v6[start:], v6[: idx + 1]], axis=0)
            a_window = (
                None
                if self._synthetic_a is None
                else np.concatenate([self._synthetic_a[start:], self._synthetic_a[: idx + 1]], axis=0)
            )

        pos = window[:, 0:3].astype(np.float32)
        rgba = _v6_to_rgba(window)

        # Fade the trail (older points more transparent)
        fade = np.linspace(0.15, 1.0, num=pos.shape[0], dtype=np.float32)
        rgba[:, 3] *= fade

        # Size scales primarily with amplitude (0.01..0.99), falling back to alpha.
        if a_window is not None and a_window.shape[0] == pos.shape[0]:
            amp = np.asarray(a_window, dtype=np.float32).clip(0.01, 0.99)
            amp01 = (amp - 0.01) / 0.98  # [0,1]
            size = _size_from_amplitude_steps(amp, base_size=3.0)
            rgba[:, 3] *= (0.25 + 0.75 * amp01).astype(np.float32)
        else:
            size = (3.0 + 6.0 * rgba[:, 3]).astype(np.float32)

        self._markers.set_data(pos, face_color=rgba, edge_width=0.0, size=size)

        a_now = None if self._synthetic_a is None else float(self._synthetic_a[idx])
        a_txt = "" if a_now is None else f"  a={a_now:.3f}"
        self._text.text = f"synthetic  t={elapsed:.2f}s  sample={idx}/{n-1}  sr={sr:.1f}Hz  trail={k}{a_txt}"


def main():
    import argparse

    p = argparse.ArgumentParser()
    p.add_argument("--sub", default="tcp://127.0.0.1:5555", help="ZeroMQ SUB endpoint (field stream)")
    p.add_argument("--thr", type=float, default=0.02, help="Amplitude threshold for rendering")
    p.add_argument("--max", type=int, default=24000, help="Max points to render (brightest kept)")
    p.add_argument(
        "--orbit-dps",
        type=float,
        default=3.0,
        help="Camera orbit speed in degrees/sec (0 disables).",
    )
    p.add_argument(
        "--synthetic",
        default=None,
        help="Path to synthetic npz (e.g. synthetic_data/qualia_session_6d.npz). If set, bypasses ZMQ.",
    )
    p.add_argument("--trail", type=int, default=120, help="Synthetic mode: number of trailing samples to render")
    args = p.parse_args()

    QualiaViewer(
        sub_addr=args.sub if args.synthetic is None else None,
        amp_threshold=args.thr,
        max_points=args.max,
        synthetic_path=args.synthetic,
        synthetic_trail=args.trail,
        orbit_dps=args.orbit_dps,
    )
    app.run()


if __name__ == "__main__":
    main()

