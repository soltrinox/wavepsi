import time
import threading
from dataclasses import dataclass
from queue import SimpleQueue
from typing import Dict, List, Optional, Tuple

import numpy as np
import vispy

# Prefer GLFW on macOS for a more compatible OpenGL context.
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


def _add_xyz_axis(parent, length: float = 1.0, width: float = 2.0) -> None:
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
    vb = scene.widgets.ViewBox(parent=canvas.scene, border_color=None, bgcolor=(0, 0, 0, 0))
    vb.camera = scene.cameras.TurntableCamera(
        fov=0,
        distance=2.6,
        elevation=float(getattr(main_camera, "elevation", 0.0)),
        azimuth=float(getattr(main_camera, "azimuth", 0.0)),
    )
    vb.camera.interactive = False
    _add_xyz_axis(vb.scene, length=1.0, width=2.0)

    def layout(_evt=None):
        w, h = canvas.size
        s = int(size_px)
        pad = int(pad_px)
        vb.rect = Rect(w - s - pad, h - s - pad, s, s)

    canvas.events.resize.connect(layout)
    layout()
    return vb


def _build_cube_grid_segments(min_xyz: np.ndarray, max_xyz: np.ndarray, step: float) -> np.ndarray:
    step = float(step)
    if step <= 0.0:
        raise ValueError("step must be > 0")

    mn = np.asarray(min_xyz, dtype=np.float32).reshape(3)
    mx = np.asarray(max_xyz, dtype=np.float32).reshape(3)
    mn, mx = np.minimum(mn, mx), np.maximum(mn, mx)

    def ticks(a: float, b: float) -> np.ndarray:
        if b - a < 1e-6:
            return np.array([a, b], dtype=np.float32)
        start = np.floor(a / step) * step
        end = np.ceil(b / step) * step
        vals = np.arange(start, end + 0.5 * step, step, dtype=np.float32)
        vals = vals[(vals >= a - 1e-6) & (vals <= b + 1e-6)]
        vals = np.unique(np.concatenate([vals, np.array([a, b], dtype=np.float32)]))
        return vals.astype(np.float32)

    xs = ticks(float(mn[0]), float(mx[0]))
    ys = ticks(float(mn[1]), float(mx[1]))
    zs = ticks(float(mn[2]), float(mx[2]))

    segs = []
    for y in ys:
        for z in zs:
            segs.append((mn[0], y, z, mx[0], y, z))
    for x in xs:
        for z in zs:
            segs.append((x, mn[1], z, x, mx[1], z))
    for x in xs:
        for y in ys:
            segs.append((x, y, mn[2], x, y, mx[2]))

    return np.asarray(segs, dtype=np.float32).reshape(-1, 3)


def _unit(v: np.ndarray) -> np.ndarray:
    v = np.asarray(v, dtype=np.float32).reshape(3)
    n = float(np.linalg.norm(v))
    if n < 1e-8:
        return np.array([0.0, 0.0, 1.0], dtype=np.float32)
    return (v / n).astype(np.float32)


def _rand_unit(rng: np.random.Generator) -> np.ndarray:
    v = rng.normal(0.0, 1.0, size=3).astype(np.float32)
    return _unit(v)


def _dda_voxels(p0: np.ndarray, p1: np.ndarray) -> np.ndarray:
    """
    Discrete voxel traversal from integer p0 to integer p1 (inclusive),
    using a simple DDA (max-axis step) to remain connected.
    """
    a = np.asarray(p0, dtype=np.int32).reshape(3)
    b = np.asarray(p1, dtype=np.int32).reshape(3)
    d = b - a
    steps = int(np.max(np.abs(d)))
    if steps <= 0:
        return a.reshape(1, 3)
    inc = d.astype(np.float32) / float(steps)
    pts = []
    cur = a.astype(np.float32)
    last = None
    for _ in range(steps + 1):
        q = np.rint(cur).astype(np.int32)
        if last is None or not np.array_equal(q, last):
            pts.append(q)
            last = q
        cur += inc
    return np.asarray(pts, dtype=np.int32)


@dataclass
class GaugeTip:
    pos: np.ndarray  # (3,) int32 voxel coords in centered space ([-128..127])
    direction: np.ndarray  # (3,) float32 unit
    gauge: int  # 6..1 (diameter proxy)
    remaining: int  # scheduled segments remaining at this gauge (ignored when continuous=True)
    continuous: bool = False  # when True, gauge==1 and keeps stepping until boundary
    clock6: int = 0  # at gauge==1 continuous: spawn 1 new branch each 6 steps
    failures: int = 0


class DendriteAxonCycle:
    """
    Generate one "cycle" of dendrite/axon branches inside a 256³ voxel cube.

    Implements the user rule:
      - 12 primary branches per cycle
      - Gauge schedule: 6→5→4→3→2→1 (with the special trunk schedule counts)
      - At each gauge g>1, branch into (g-1) children at gauge (g-1)
      - At gauge=1, continue stepping, and spawn 1 new branch every 6 rounds

    Collision constraint (interpreting “no greater than 1.168 on any axis toward an existing path”):
      - Forbid placing a voxel that is axis-adjacent (6-neighborhood) to any occupied voxel,
        except for the immediate predecessor voxel of the current step.
    """

    def __init__(self, seed: int, branches: int, max_voxels: int, grid_size: int = 256):
        self.grid_size = int(grid_size)
        if self.grid_size != 256:
            raise ValueError("This visualization is designed for exactly 256x256x256.")
        self.half = self.grid_size // 2  # 128

        self.rng = np.random.default_rng(int(seed))
        self.branches = int(branches)
        self.max_voxels = int(max_voxels)

        self.occ = np.zeros((self.grid_size, self.grid_size, self.grid_size), dtype=np.uint8)
        self.occupied_count = 0

        self._tiers: Dict[int, List[Tuple[np.ndarray, np.ndarray]]] = {0: [], 1: [], 2: [], 3: []}
        self._tips: List[GaugeTip] = []
        self._schedule_counts = {6: 4, 5: 5, 4: 4, 3: 3, 2: 2, 1: 1}

    def _to_idx(self, p: np.ndarray) -> Tuple[int, int, int]:
        q = np.asarray(p, dtype=np.int32).reshape(3)
        return int(q[0] + self.half), int(q[1] + self.half), int(q[2] + self.half)

    def _in_bounds(self, p: np.ndarray) -> bool:
        q = np.asarray(p, dtype=np.int32).reshape(3)
        return bool(np.all(q >= -self.half) and np.all(q <= (self.half - 1)))

    def _is_valid_next(self, nxt: np.ndarray, prev: np.ndarray) -> bool:
        if not self._in_bounds(nxt):
            return False
        ix, iy, iz = self._to_idx(nxt)
        if self.occ[ix, iy, iz] != 0:
            return False

        # Enforce the "no closer than ~1.168 along any axis" rule by forbidding
        # axis-adjacent occupancy (distance 1) except for the immediate predecessor.
        prev = np.asarray(prev, dtype=np.int32).reshape(3)
        nxt = np.asarray(nxt, dtype=np.int32).reshape(3)
        for dx, dy, dz in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)):
            nb = nxt + np.array([dx, dy, dz], dtype=np.int32)
            if not self._in_bounds(nb):
                continue
            if np.array_equal(nb, prev):
                continue
            jx, jy, jz = self._to_idx(nb)
            if self.occ[jx, jy, jz] != 0:
                return False
        return True

    def _occupy(self, p: np.ndarray) -> None:
        ix, iy, iz = self._to_idx(p)
        if self.occ[ix, iy, iz] == 0:
            self.occ[ix, iy, iz] = 1
            self.occupied_count += 1

    def _try_add_polyline(self, pts: np.ndarray, tier: int) -> bool:
        """
        Attempt to add a polyline defined by integer voxels pts (shape (K,3)).
        If any intermediate step violates constraints, reject the entire polyline.
        On success, records segments as consecutive voxel pairs (for line rendering).
        """
        if pts.shape[0] < 2:
            return True
        # Validate all steps first, so we can reject atomically.
        for i in range(1, pts.shape[0]):
            if not self._is_valid_next(pts[i], pts[i - 1]):
                return False

        # Commit
        for i in range(1, pts.shape[0]):
            a = pts[i - 1].astype(np.int32)
            b = pts[i].astype(np.int32)
            self._occupy(b)
            self._tiers[int(tier)].append((a, b))
        return True

    def _pick_outward_dir(self, pos: np.ndarray, base_dir: Optional[np.ndarray], noise: float) -> np.ndarray:
        pos = np.asarray(pos, dtype=np.float32).reshape(3)
        outward = _unit(pos) if float(np.linalg.norm(pos)) > 1e-6 else _rand_unit(self.rng)
        if base_dir is None:
            v = outward + noise * _rand_unit(self.rng)
        else:
            v = 0.65 * _unit(base_dir) + 0.35 * outward + noise * _rand_unit(self.rng)
        return _unit(v)

    def _gauge_to_tier(self, gauge: int) -> int:
        # 6/5 thick → 0, 4 → 1, 3 → 2, 2/1 hairlines → 3
        g = int(gauge)
        if g >= 5:
            return 0
        if g == 4:
            return 1
        if g == 3:
            return 2
        return 3

    def _spawn_children(self, tip: GaugeTip, next_gauge: int) -> None:
        n = max(0, int(tip.gauge) - 1)
        if n <= 0:
            return
        rem = int(self._schedule_counts[int(next_gauge)])
        base = tip.direction
        for _ in range(n):
            # Spread children away from parent direction, biased outward.
            d2 = _unit(0.55 * base + 0.75 * _rand_unit(self.rng))
            d2 = self._pick_outward_dir(tip.pos.astype(np.float32), d2, noise=0.45)
            self._tips.append(
                GaugeTip(
                    pos=tip.pos.copy(),
                    direction=d2,
                    gauge=int(next_gauge),
                    remaining=rem,
                    continuous=False,
                    clock6=0,
                    failures=0,
                )
            )

    def _step_tip_once(self, tip: GaugeTip) -> bool:
        """
        Attempt one growth step for a tip. Returns True if it grew, False if blocked.
        """
        # Re-bias direction outward each step so it keeps heading to the cube boundary.
        tip.direction = self._pick_outward_dir(tip.pos.astype(np.float32), tip.direction, noise=0.30 + 0.08 * (6 - tip.gauge))

        seg_len = 1 if tip.continuous else int(tip.gauge)
        target = tip.pos.astype(np.float32) + tip.direction * float(seg_len)
        target_i = np.rint(target).astype(np.int32)
        vox = _dda_voxels(tip.pos, target_i)
        if vox.shape[0] < 2:
            return False

        tier = self._gauge_to_tier(tip.gauge)
        ok = self._try_add_polyline(vox, tier=tier)
        if not ok:
            return False

        tip.pos = vox[-1].copy()

        # Scheduled gauge decrement logic.
        if not tip.continuous:
            tip.remaining -= 1
            if tip.remaining <= 0:
                if tip.gauge > 1:
                    next_g = int(tip.gauge) - 1
                    # Branch into (gauge-1) divisions at the next gauge.
                    self._spawn_children(tip, next_gauge=next_g)
                    return True  # caller will remove this parent tip
                # gauge == 1: after its single scheduled step, switch to continuous.
                tip.continuous = True
                tip.clock6 = 0

        # Continuous gauge=1: spawn 1 new branch every 6 rounds.
        if tip.continuous and int(tip.gauge) == 1:
            tip.clock6 += 1
            if tip.clock6 % 6 == 0:
                d2 = self._pick_outward_dir(tip.pos.astype(np.float32), tip.direction, noise=0.60)
                self._tips.append(
                    GaugeTip(
                        pos=tip.pos.copy(),
                        direction=d2,
                        gauge=1,
                        remaining=0,
                        continuous=True,
                        clock6=0,
                        failures=0,
                    )
                )

        return True

    def generate(self, max_steps: int = 25_000, max_active_tips: int = 5000) -> None:
        origin = np.array([0, 0, 0], dtype=np.int32)
        self._occupy(origin)

        # Create the 12 primary branches at gauge 6.
        rem6 = int(self._schedule_counts[6])
        for _ in range(int(self.branches)):
            d = _rand_unit(self.rng)
            self._tips.append(GaugeTip(pos=origin.copy(), direction=d, gauge=6, remaining=rem6))

        steps = 0
        while self._tips and self.occupied_count < self.max_voxels and steps < int(max_steps):
            if len(self._tips) > int(max_active_tips):
                # Keep the system bounded: randomly thin the tip set.
                keep = self.rng.choice(len(self._tips), size=int(max_active_tips), replace=False)
                self._tips = [self._tips[int(i)] for i in keep]

            i = int(self.rng.integers(0, len(self._tips)))
            tip = self._tips[i]
            if not self._in_bounds(tip.pos):
                self._tips.pop(i)
                continue

            grew = self._step_tip_once(tip)
            if not grew:
                tip.failures += 1
                if tip.failures >= 22:
                    self._tips.pop(i)
                steps += 1
                continue

            # If we just completed a scheduled gauge>1 step-set, _step_tip_once()
            # indicates it by leaving the parent unchanged but expecting removal.
            if (not tip.continuous) and tip.remaining <= 0 and tip.gauge > 1:
                self._tips.pop(i)

            steps += 1

    def segments_by_tier(self) -> Dict[int, np.ndarray]:
        """
        Returns:
          dict tier -> pos array (2*M,3) float32 suitable for Line(connect='segments')
        """
        out: Dict[int, np.ndarray] = {}
        for tier, segs in self._tiers.items():
            if not segs:
                out[tier] = np.zeros((0, 3), dtype=np.float32)
                continue
            pos = np.asarray([p for ab in segs for p in ab], dtype=np.float32).reshape(-1, 3)
            out[int(tier)] = pos
        return out


class DendriteAxonViewer(scene.SceneCanvas):
    def __init__(
        self,
        seed: int = 7,
        orbit_dps: float = 3.0,
        branches_per_cycle: int = 12,
        cycle_sec: float = 3.0,
        fade_sec: float = 5.0,
        max_voxels: int = 140_000,
        gen_steps: int = 25_000,
    ):
        scene.SceneCanvas.__init__(
            self,
            title="Dendrite-Axon (256³) — organic branching growth",
            keys="interactive",
            size=(1280, 800),
            bgcolor="#06070a",
        )
        self.unfreeze()

        self._view = self.central_widget.add_view()
        self._view.camera = scene.cameras.TurntableCamera(fov=45, distance=380.0, elevation=22, azimuth=35)

        # Orbit multiplier (requested tuning).
        self._orbit_speed_mult = 1.75
        self._orbit_dps = float(orbit_dps)
        self._orbit_enabled = self._orbit_dps > 0.0
        self._orbit_start = time.time()
        self._orbit_base_azimuth = float(getattr(self._view.camera, "azimuth", 0.0))

        self._text = scene.visuals.Text(
            "dendrite-axon: initializing…",
            color="#9FFFE6",
            font_size=14,
            pos=(12, 24),
            parent=self.scene,
        )

        # Cube grid spanning exactly 256^3 centered at origin: [-128..127] on each axis.
        mn = np.array([-128.0, -128.0, -128.0], dtype=np.float32)
        mx = np.array([127.0, 127.0, 127.0], dtype=np.float32)
        grid_step = 16.0
        grid_pos = _build_cube_grid_segments(mn, mx, step=grid_step)
        self._cube_grid = scene.visuals.Line(
            pos=grid_pos,
            color=(0.10, 0.80, 0.70, 0.08),
            width=1.0,
            connect="segments",
            parent=self._view.scene,
            method="gl",
        )

        self._orient_widget = _add_orientation_widget(self, self._view.camera, size_px=110, pad_px=14)

        # Cycle timing: generate 12 branches every 3s, fade over 5s.
        self._seed0 = int(seed)
        self._cycle_sec = float(cycle_sec)
        self._fade_sec = float(fade_sec)
        self._branches_per_cycle = int(branches_per_cycle)
        self._max_voxels = int(max_voxels)
        self._gen_steps = int(gen_steps)
        self._cycle_start = None
        self._cycle_index = 0
        self._cycle_segments: Dict[int, np.ndarray] = {0: np.zeros((0, 3), dtype=np.float32),
                                                      1: np.zeros((0, 3), dtype=np.float32),
                                                      2: np.zeros((0, 3), dtype=np.float32),
                                                      3: np.zeros((0, 3), dtype=np.float32)}
        self._cycle_voxels = 0
        self._result_q: SimpleQueue = SimpleQueue()
        self._worker: Optional[threading.Thread] = None
        self._next_ready: Optional[Tuple[Dict[int, np.ndarray], int]] = None

        self._tier_visuals: Dict[int, scene.visuals.Line] = {}
        self._tier_style = {
            0: dict(color=(0.10, 0.95, 0.85, 0.95), width=5.0),  # trunk (cyan)
            1: dict(color=(0.30, 1.00, 0.20, 0.75), width=3.0),  # thick branches (green)
            2: dict(color=(0.55, 0.40, 1.00, 0.60), width=2.0),  # fine branches (violet)
            3: dict(color=(1.00, 0.20, 0.90, 0.45), width=1.0),  # hairlines (magenta)
        }
        for tier in (0, 1, 2, 3):
            style = self._tier_style[tier]
            self._tier_visuals[tier] = scene.visuals.Line(
                pos=np.zeros((0, 3), dtype=np.float32),
                color=style["color"],
                width=style["width"],
                connect="segments",
                parent=self._view.scene,
                method="gl",
            )

        # Generate the first cycle in the background.
        self._cycle_start = time.time()
        self._cycle_index = 0
        self._kick_worker(next_index=1)
        self._last_update = 0.0
        self._timer = app.Timer(interval=1 / 60, connect=self.on_timer, start=True)
        self.show()

    def _kick_worker(self, next_index: int) -> None:
        # Only one worker at a time.
        if self._worker is not None and self._worker.is_alive():
            return

        cycle_seed = self._seed0 + 1000 * int(next_index)
        branches = self._branches_per_cycle
        max_voxels = self._max_voxels
        gen_steps = self._gen_steps

        def run():
            gen = DendriteAxonCycle(seed=cycle_seed, branches=branches, max_voxels=max_voxels)
            gen.generate(max_steps=gen_steps)
            self._result_q.put((gen.segments_by_tier(), int(gen.occupied_count)))

        self._worker = threading.Thread(target=run, daemon=True)
        self._worker.start()

    def on_timer(self, _event):
        # Orbit camera slowly (optional)
        if self._orbit_enabled:
            elapsed = float(time.time() - self._orbit_start)
            self._view.camera.azimuth = (
                self._orbit_base_azimuth + (self._orbit_dps * self._orbit_speed_mult) * elapsed
            ) % 360.0

        # Keep orientation legend synced
        if getattr(self, "_orient_widget", None) is not None:
            try:
                self._orient_widget.camera.azimuth = float(self._view.camera.azimuth)
                self._orient_widget.camera.elevation = float(self._view.camera.elevation)
            except Exception:
                pass

        now = time.time()
        if self._cycle_start is None:
            self._cycle_start = now

        # Drain any finished worker result (non-blocking).
        while True:
            try:
                self._next_ready = self._result_q.get_nowait()
            except Exception:
                break

        # First render: as soon as the first cycle is computed, display it immediately.
        if self._cycle_index == 0 and self._next_ready is not None and int(self._cycle_voxels) == 0:
            segs, vox = self._next_ready
            self._next_ready = None
            self._cycle_index = 1
            self._cycle_start = now
            self._cycle_segments = segs
            self._cycle_voxels = int(vox)

        age = float(now - self._cycle_start)

        # If it's time to roll the cycle and we have a precomputed one, swap.
        if age >= self._cycle_sec and self._next_ready is not None:
            segs, vox = self._next_ready
            self._next_ready = None
            self._cycle_index += 1
            self._cycle_start = now
            self._cycle_segments = segs
            self._cycle_voxels = int(vox)
            age = 0.0
            # Kick off the next cycle immediately.
            self._kick_worker(next_index=self._cycle_index + 1)

        # Ensure we always have a worker running for the next cycle.
        self._kick_worker(next_index=self._cycle_index + 1)

        fade = 1.0
        if self._fade_sec > 1e-6:
            fade = float(np.clip(1.0 - (age / self._fade_sec), 0.0, 1.0))

        # Render current cycle with fade applied to alpha.
        for tier, pos in self._cycle_segments.items():
            base = self._tier_style[int(tier)]["color"]
            color = (float(base[0]), float(base[1]), float(base[2]), float(base[3]) * fade)
            self._tier_visuals[int(tier)].set_data(pos=pos, color=color)

        if now - self._last_update > 0.08:
            self._last_update = now
            self._text.text = (
                f"dendrite-axon  cycle={self._cycle_index}  age={age:0.2f}s  fade={fade:0.2f}  "
                f"branches={self._branches_per_cycle}  voxels={int(self._cycle_voxels):,}"
            )

        self.update()


def main():
    import argparse

    p = argparse.ArgumentParser()
    p.add_argument("--seed", type=int, default=7, help="RNG seed")
    p.add_argument("--orbit-dps", type=float, default=3.0, help="Camera orbit degrees/sec (0 disables)")
    p.add_argument("--branches-per-cycle", type=int, default=12, help="Primary branches generated each cycle")
    p.add_argument("--cycle-sec", type=float, default=3.0, help="Seconds per cycle before regeneration")
    p.add_argument("--fade-sec", type=float, default=5.0, help="Seconds to fade the current cycle to transparent")
    p.add_argument("--max-voxels", type=int, default=140_000, help="Cap total occupied voxels")
    p.add_argument("--gen-steps", type=int, default=25_000, help="Compute budget per cycle (higher = denser, slower)")
    args = p.parse_args()

    DendriteAxonViewer(
        seed=args.seed,
        orbit_dps=args.orbit_dps,
        branches_per_cycle=args.branches_per_cycle,
        cycle_sec=args.cycle_sec,
        fade_sec=args.fade_sec,
        max_voxels=args.max_voxels,
        gen_steps=args.gen_steps,
    )
    app.run()


if __name__ == "__main__":
    main()

