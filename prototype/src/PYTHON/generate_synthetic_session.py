import argparse
import json
import math
from pathlib import Path
from typing import Tuple

import numpy as np


def _smooth_noise(rng: np.random.Generator, n: int, sigma: float = 9.0) -> np.ndarray:
    """Gaussian-smoothed noise using frequency-domain low-pass."""
    x = rng.normal(0.0, 1.0, size=n).astype(np.float32)
    # Simple low-pass: attenuate higher frequencies
    freqs = np.fft.rfftfreq(n, d=1.0)
    H = np.exp(-(freqs * sigma) ** 2).astype(np.float32)
    X = np.fft.rfft(x)
    y = np.fft.irfft(X * H, n=n).astype(np.float32)
    y -= y.mean()
    y /= (y.std() + 1e-6)
    return y


def synthesize_session(
    duration_sec: float,
    sample_rate_hz: float,
    seed: int,
) -> Tuple[np.ndarray, np.ndarray, np.ndarray]:
    """
    Returns:
      t_sec: (N,)
      v6:    (N,6)  [x,y,z,q0,q1,q2] where q* are "quality" channels
      a:     (N,)   amplitude in [0.01, 0.99] with decay dynamics
    """
    n = int(round(duration_sec * sample_rate_hz))
    t = (np.arange(n, dtype=np.float32) / float(sample_rate_hz)).astype(np.float32)
    rng = np.random.default_rng(seed)

    # 3D trajectory (smooth + periodic + mild drift)
    n0 = _smooth_noise(rng, n, sigma=6.5)
    n1 = _smooth_noise(rng, n, sigma=7.5)
    n2 = _smooth_noise(rng, n, sigma=8.5)

    # Lissajous-ish base (keeps it "sensorimotor-like")
    x = 0.75 * np.sin(2 * math.pi * 0.11 * t + 0.4) + 0.18 * np.sin(2 * math.pi * 0.031 * t)
    y = 0.75 * np.sin(2 * math.pi * 0.07 * t + 1.2) + 0.18 * np.sin(2 * math.pi * 0.043 * t)
    z = 0.55 * np.sin(2 * math.pi * 0.05 * t + 2.1) + 0.18 * np.sin(2 * math.pi * 0.029 * t)

    drift = (t / max(duration_sec, 1e-6)) - 0.5
    x = (x + 0.15 * n0 + 0.10 * drift).astype(np.float32)
    y = (y + 0.15 * n1 - 0.08 * drift).astype(np.float32)
    z = (z + 0.15 * n2).astype(np.float32)

    xyz = np.stack([x, y, z], axis=1).astype(np.float32)
    xyz -= xyz.mean(axis=0, keepdims=True)
    xyz /= (xyz.std(axis=0, keepdims=True) + 1e-6)

    # 3 "quality" channels (correlated, smooth, bounded)
    qn0 = _smooth_noise(rng, n, sigma=10.0)
    qn1 = _smooth_noise(rng, n, sigma=12.0)
    qn2 = _smooth_noise(rng, n, sigma=14.0)

    q0 = 0.7 * np.sin(2 * math.pi * 0.13 * t) + 0.35 * np.sin(2 * math.pi * 0.017 * t + 0.9) + 0.30 * qn0
    q1 = 0.7 * np.sin(2 * math.pi * 0.09 * t + 1.0) + 0.35 * np.sin(2 * math.pi * 0.021 * t + 0.2) + 0.30 * qn1
    q2 = 0.7 * np.sin(2 * math.pi * 0.06 * t + 2.0) + 0.35 * np.sin(2 * math.pi * 0.027 * t + 1.6) + 0.30 * qn2

    qual = np.stack([q0, q1, q2], axis=1).astype(np.float32)
    # squash to [-1, 1] smoothly
    qual = np.tanh(qual).astype(np.float32)

    v6 = np.concatenate([xyz, qual], axis=1).astype(np.float32)

    # Amplitude: explicit decay + injection (to mirror the Rust field's "a" + decay).
    # Keep amplitude in [0.01, 0.99].
    dt = 1.0 / float(sample_rate_hz)
    # Slow decay by 10× (points persist longer): larger tau => slower exponential decay.
    tau_decay = 22.0  # seconds
    decay = math.exp(-dt / max(tau_decay, 1e-6))

    inj_base = _smooth_noise(rng, n, sigma=18.0)
    inj_base = (inj_base - inj_base.min()) / (inj_base.max() - inj_base.min() + 1e-6)  # [0,1]
    # Most of the time: tiny injections; occasionally: a noticeable bump.
    spike_mask = rng.random(n) < 0.045
    spike = np.zeros(n, dtype=np.float32)
    spike[spike_mask] = rng.uniform(0.25, 0.85, size=int(spike_mask.sum())).astype(np.float32)
    inj = (0.02 * inj_base.astype(np.float32) + spike).astype(np.float32)

    a = np.empty(n, dtype=np.float32)
    amp = 0.01
    for i in range(n):
        amp = max(0.01, float(amp) * decay + float(inj[i]))
        if amp > 0.99:
            amp = 0.99
        a[i] = amp

    # Ensure we span the requested range (0.01..0.99) while preserving decay shape:
    amin = float(a.min())
    amax = float(a.max())
    if amax - amin > 1e-6:
        a = 0.01 + 0.98 * ((a - amin) / (amax - amin))
        a = a.clip(0.01, 0.99).astype(np.float32)
    else:
        a[:] = 0.01

    return t, v6, a


def main() -> None:
    p = argparse.ArgumentParser(description="Generate a 6D synthetic sensory session (5 min @ 10Hz by default).")
    p.add_argument("--out_dir", default="synthetic_data", help="Output directory (relative to this script)")
    p.add_argument("--duration_sec", type=float, default=5.0 * 60.0)
    p.add_argument("--sample_rate_hz", type=float, default=10.0)
    p.add_argument("--seed", type=int, default=1337)
    args = p.parse_args()

    out_dir = (Path(__file__).resolve().parent / args.out_dir).resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    t_sec, v6, a = synthesize_session(args.duration_sec, args.sample_rate_hz, args.seed)

    npz_path = out_dir / "qualia_session_6d.npz"
    np.savez_compressed(
        npz_path,
        t_sec=t_sec.astype(np.float32),
        v6=v6.astype(np.float32),
        a=a.astype(np.float32),
        sample_rate_hz=np.array([args.sample_rate_hz], dtype=np.float32),
        duration_sec=np.array([args.duration_sec], dtype=np.float32),
        seed=np.array([args.seed], dtype=np.int32),
    )

    meta = {
        "file": npz_path.name,
        "samples": int(v6.shape[0]),
        "sample_rate_hz": float(args.sample_rate_hz),
        "duration_sec": float(args.duration_sec),
        "seed": int(args.seed),
        "shape_v6": [int(v6.shape[0]), int(v6.shape[1])],
        "shape_a": [int(a.shape[0])],
        "columns": ["x", "y", "z", "q0", "q1", "q2", "a"],
        "amplitude_range": [float(a.min()), float(a.max())],
    }
    (out_dir / "qualia_session_6d.meta.json").write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")

    print(f"Wrote {npz_path} ({meta['samples']} samples, {meta['duration_sec']}s @ {meta['sample_rate_hz']}Hz)")


if __name__ == "__main__":
    main()

