#!/usr/bin/env python3
"""
Tensor Grid Visualizer - Interactive ASCII Grid Display

Displays sensory tensor injection values as a grid of tensor values,
showing distinct numeric values that update every 2 seconds.
Designed to observe slow changes from the 1-second synthesizer update rate.

Features:
- Grid-based display showing actual tensor values
- Multiple z-slice visualization
- Color-coded intensity (ANSI colors)
- Statistics summary per slice
- Animated progress indicator showing update timing
"""

import argparse
import sys
import time
from typing import Optional, Tuple, List
from dataclasses import dataclass

import msgpack
import numpy as np
import zmq


# ANSI color codes for different intensity bands
COLORS = {
    'reset': "\033[0m",
    'bold': "\033[1m",
    'dim': "\033[2m",
    # Intensity gradient colors (blue -> cyan -> green -> yellow -> red)
    'zero': "\033[38;5;236m",      # Very dark (near-zero values)
    'low': "\033[38;5;24m",        # Dark blue (low values)
    'med_low': "\033[38;5;30m",    # Cyan (medium-low)
    'medium': "\033[38;5;34m",     # Green (medium)
    'med_high': "\033[38;5;214m",  # Orange (medium-high)
    'high': "\033[38;5;196m",      # Red (high values)
    # UI elements
    'header': "\033[38;5;45m",     # Bright cyan
    'border': "\033[38;5;240m",    # Gray
    'highlight': "\033[38;5;226m", # Yellow
    'time': "\033[38;5;141m",      # Purple
}


@dataclass
class TensorStats:
    """Statistics for a tensor slice."""
    min_val: float
    max_val: float
    mean_val: float
    std_val: float
    nonzero_count: int
    total_count: int


def get_intensity_color(value: float, vmin: float, vmax: float) -> str:
    """Get ANSI color code based on intensity level."""
    if vmax <= vmin:
        return COLORS['zero']
    
    # Normalize to [0, 1]
    if value < 1e-6:
        return COLORS['zero']
    
    normalized = (value - vmin) / (vmax - vmin + 1e-6)
    normalized = max(0.0, min(1.0, normalized))
    
    # Map to color bands
    if normalized < 0.01:
        return COLORS['zero']
    elif normalized < 0.2:
        return COLORS['low']
    elif normalized < 0.4:
        return COLORS['med_low']
    elif normalized < 0.6:
        return COLORS['medium']
    elif normalized < 0.8:
        return COLORS['med_high']
    else:
        return COLORS['high']


def format_value(value: float, width: int = 6) -> str:
    """Format a float value for display."""
    if abs(value) < 0.001:
        return " " * (width - 1) + "·"  # Zero indicator
    elif abs(value) < 10:
        return f"{value:>{width}.3f}"
    elif abs(value) < 100:
        return f"{value:>{width}.2f}"
    else:
        return f"{value:>{width}.1f}"


def calculate_stats(arr: np.ndarray) -> TensorStats:
    """Calculate statistics for a tensor array."""
    return TensorStats(
        min_val=float(np.min(arr)),
        max_val=float(np.max(arr)),
        mean_val=float(np.mean(arr)),
        std_val=float(np.std(arr)),
        nonzero_count=int(np.sum(arr > 0.001)),
        total_count=arr.size
    )


def create_grid_display(slice_2d: np.ndarray, z_idx: int, nz: int, 
                        vmin: float, vmax: float,
                        sample_step: int = 1) -> List[str]:
    """Create a grid display of tensor values.
    
    Args:
        slice_2d: 2D numpy array (ny, nx)
        z_idx: Z index of this slice
        nz: Total number of z slices
        vmin: Minimum value for color scaling
        vmax: Maximum value for color scaling
        sample_step: Step size for sampling (1 = all values)
        
    Returns:
        List of formatted strings for display
    """
    ny, nx = slice_2d.shape
    lines = []
    
    # Header for this slice
    stats = calculate_stats(slice_2d)
    
    header = f"{COLORS['header']}╔{'═' * 60}╗{COLORS['reset']}"
    lines.append(header)
    
    title = f"{COLORS['header']}║ Z-Slice {z_idx}/{nz-1}  "
    title += f"Min: {stats.min_val:.4f}  Max: {stats.max_val:.4f}  "
    title += f"μ: {stats.mean_val:.4f}  σ: {stats.std_val:.4f}"
    title += " " * (60 - len(title) + len(COLORS['header']) + len(COLORS['reset']) + 3)
    title += f"{COLORS['header']}║{COLORS['reset']}"
    lines.append(title)
    
    nonzero_pct = 100 * stats.nonzero_count / max(1, stats.total_count)
    subtitle = f"{COLORS['header']}║ Active: {stats.nonzero_count}/{stats.total_count} ({nonzero_pct:.1f}%)"
    subtitle += " " * (62 - len(subtitle) + len(COLORS['header']) + len(COLORS['reset']) + 3)
    subtitle += f"{COLORS['header']}║{COLORS['reset']}"
    lines.append(subtitle)
    
    lines.append(f"{COLORS['header']}╠{'═' * 60}╣{COLORS['reset']}")
    
    # Determine sampling to fit display
    max_display_cols = 8  # Number of columns to show
    max_display_rows = 6  # Number of rows to show
    
    col_step = max(1, nx // max_display_cols)
    row_step = max(1, ny // max_display_rows)
    
    # Column indices
    col_indices = list(range(0, nx, col_step))[:max_display_cols]
    row_indices = list(range(0, ny, row_step))[:max_display_rows]
    
    # Column header
    col_header = f"{COLORS['border']}║ y\\x "
    for x in col_indices:
        col_header += f"{COLORS['dim']}{x:>6}{COLORS['reset']} "
    col_header += f"{COLORS['border']}║{COLORS['reset']}"
    lines.append(col_header)
    
    lines.append(f"{COLORS['border']}║{'─' * 60}║{COLORS['reset']}")
    
    # Grid values
    for y in row_indices:
        row_str = f"{COLORS['border']}║{COLORS['dim']}{y:>4} {COLORS['reset']}"
        for x in col_indices:
            value = float(slice_2d[y, x])
            color = get_intensity_color(value, vmin, vmax)
            formatted = format_value(value)
            row_str += f"{color}{formatted}{COLORS['reset']} "
        row_str += f"{COLORS['border']}║{COLORS['reset']}"
        lines.append(row_str)
    
    lines.append(f"{COLORS['header']}╚{'═' * 60}╝{COLORS['reset']}")
    
    return lines


def create_comparison_bar(value: float, vmin: float, vmax: float, width: int = 40) -> str:
    """Create a horizontal bar showing value position."""
    if vmax <= vmin:
        return "│" + " " * width + "│"
    
    normalized = (value - vmin) / (vmax - vmin + 1e-6)
    normalized = max(0.0, min(1.0, normalized))
    pos = int(normalized * (width - 1))
    
    bar = "│"
    for i in range(width):
        if i == pos:
            bar += f"{COLORS['highlight']}█{COLORS['reset']}"
        elif i < pos:
            bar += "░"
        else:
            bar += " "
    bar += "│"
    return bar


def reshape_tensor(inj: List[float], dims: Tuple[int, int, int]) -> np.ndarray:
    """Reshape flattened injection array to 3D tensor.
    
    Args:
        inj: Flattened injection array (x-fastest order)
        dims: Dimensions (nx, ny, nz)
        
    Returns:
        3D numpy array of shape (nz, ny, nx)
    """
    nx, ny, nz = dims
    arr = np.array(inj, dtype=np.float32)
    # Reshape to (nx, ny, nz) then transpose to (nz, ny, nx) for easier slicing
    arr_3d = arr.reshape((nx, ny, nz), order='C')
    return np.transpose(arr_3d, (2, 1, 0))  # (nz, ny, nx)


def print_banner():
    """Print application banner."""
    banner = f"""
{COLORS['header']}╔══════════════════════════════════════════════════════════════════╗
║   TENSOR GRID VISUALIZER - Synthetic Sensory Stream Monitor      ║
║   Observing slow changes from 1-second synthesizer updates       ║
╚══════════════════════════════════════════════════════════════════╝{COLORS['reset']}
"""
    print(banner)


def print_meta(meta: Optional[dict], t_sec: float, dt_sec: float, dims: Tuple[int, int, int]):
    """Print metadata section."""
    print(f"\n{COLORS['time']}┌─ Time & Meta ───────────────────────────────────────────────────┐{COLORS['reset']}")
    print(f"{COLORS['time']}│ Simulation Time: {t_sec:>8.2f}s   dt: {dt_sec:.3f}s   "
          f"Dims: {dims[0]}×{dims[1]}×{dims[2]}{' ' * 10}│{COLORS['reset']}")
    
    if meta:
        meta_items = []
        if meta.get("state_idx") is not None:
            meta_items.append(f"State: {meta['state_idx']}")
        if meta.get("mod_freq_hz") is not None:
            meta_items.append(f"Freq: {meta['mod_freq_hz']:.3f} Hz")
        if meta.get("amplitude") is not None:
            meta_items.append(f"Amplitude: {meta['amplitude']:.4f}")
        
        if meta_items:
            meta_str = "  |  ".join(meta_items)
            print(f"{COLORS['time']}│ {meta_str}{' ' * (66 - len(meta_str))}│{COLORS['reset']}")
    
    print(f"{COLORS['time']}└─────────────────────────────────────────────────────────────────┘{COLORS['reset']}")


def print_amplitude_indicator(amplitude: Optional[float], vmin: float = 0.0, vmax: float = 1.0):
    """Print a visual amplitude indicator."""
    if amplitude is None:
        return
    
    print(f"\n{COLORS['highlight']}Amplitude Level:{COLORS['reset']}")
    bar = create_comparison_bar(amplitude, vmin, vmax, width=50)
    print(f"  {vmin:.2f} {bar} {vmax:.2f}")
    
    # Show phase indicator (amplitude follows sin wave)
    # Estimate phase from amplitude: A = A0 + A1*sin(φ) → sin(φ) = (A - A0)/A1
    a0, a1 = 0.3, 0.4  # Default values from synthetic_sensory
    if a1 > 0:
        sin_phi = (amplitude - a0) / a1
        sin_phi = max(-1.0, min(1.0, sin_phi))
        phase = np.arcsin(sin_phi)
        phase_deg = np.degrees(phase)
        print(f"  Estimated phase: {phase_deg:+.0f}° (sin cycle)")


def main():
    parser = argparse.ArgumentParser(
        description="Display sensory tensor as grid of numeric values"
    )
    parser.add_argument(
        "--sub-addr",
        type=str,
        default="tcp://127.0.0.1:5557",
        help="ZMQ SUB address to connect (default: tcp://127.0.0.1:5557 - synthetic_sensory pub)",
    )
    parser.add_argument(
        "--refresh-interval",
        type=float,
        default=2.0,
        help="Refresh interval in seconds (default: 2.0)",
    )
    parser.add_argument(
        "--num-slices",
        type=int,
        default=3,
        help="Number of z-slices to display (default: 3)",
    )
    parser.add_argument(
        "--no-clear",
        action="store_true",
        help="Don't clear screen between updates (useful for logging)",
    )
    
    args = parser.parse_args()
    
    # Initialize ZMQ
    ctx = zmq.Context()
    sub = ctx.socket(zmq.SUB)
    sub.connect(args.sub_addr)
    sub.setsockopt(zmq.SUBSCRIBE, b"sensory")
    
    print_banner()
    print(f"Connected to {args.sub_addr}")
    print(f"Refresh interval: {args.refresh_interval}s")
    print(f"Displaying {args.num_slices} z-slices")
    print("Waiting for sensory tensor messages...")
    print("Press Ctrl+C to exit\n")
    
    last_display_time = 0.0
    last_tensor: Optional[np.ndarray] = None
    last_dims: Optional[Tuple[int, int, int]] = None
    last_meta: Optional[dict] = None
    last_t_sec: float = 0.0
    last_dt_sec: float = 1.0
    message_count = 0
    
    try:
        while True:
            # Check for new messages (non-blocking with timeout)
            try:
                sub.setsockopt(zmq.RCVTIMEO, 100)  # 100ms timeout
                parts = sub.recv_multipart()
                if len(parts) == 2 and parts[0] == b"sensory":
                    msg = msgpack.unpackb(parts[1], raw=False)
                    
                    dims = tuple(msg["dims"])
                    inj = msg["inj"]
                    
                    last_tensor = reshape_tensor(inj, dims)
                    last_dims = dims
                    last_t_sec = msg.get("t_sec", 0.0)
                    last_dt_sec = msg.get("dt_sec", 1.0)
                    last_meta = msg.get("meta")
                    message_count += 1
                    
            except zmq.Again:
                pass
            except KeyboardInterrupt:
                break
            except Exception as e:
                print(f"Error: {e}", file=sys.stderr)
                time.sleep(0.1)
                continue
            
            # Check if it's time to refresh display
            now = time.time()
            if last_tensor is not None and (now - last_display_time >= args.refresh_interval):
                if not args.no_clear:
                    print("\033[2J\033[H", end="")  # Clear and move to top
                
                print_banner()
                print_meta(last_meta, last_t_sec, last_dt_sec, last_dims)
                
                # Show amplitude indicator if available
                if last_meta and last_meta.get("amplitude") is not None:
                    print_amplitude_indicator(last_meta["amplitude"], 0.0, 1.0)
                
                # Global tensor statistics
                global_stats = calculate_stats(last_tensor)
                print(f"\n{COLORS['bold']}Global Tensor Statistics:{COLORS['reset']}")
                print(f"  Range: [{global_stats.min_val:.4f}, {global_stats.max_val:.4f}]")
                print(f"  Mean:  {global_stats.mean_val:.4f}  Std: {global_stats.std_val:.4f}")
                print(f"  Non-zero: {global_stats.nonzero_count}/{global_stats.total_count} "
                      f"({100*global_stats.nonzero_count/max(1,global_stats.total_count):.1f}%)")
                
                nz, ny, nx = last_tensor.shape
                
                # Determine which slices to display
                num_slices = min(args.num_slices, nz)
                if num_slices >= nz:
                    slice_indices = list(range(nz))
                else:
                    # Evenly spaced slices including first and last
                    step = (nz - 1) / max(1, num_slices - 1) if num_slices > 1 else 0
                    slice_indices = [int(round(i * step)) for i in range(num_slices)]
                
                print(f"\n{COLORS['bold']}Z-Slice Grid Views (sampled):{COLORS['reset']}")
                
                for z in slice_indices:
                    slice_2d = last_tensor[z, :, :]
                    lines = create_grid_display(
                        slice_2d, z, nz,
                        global_stats.min_val, global_stats.max_val
                    )
                    for line in lines:
                        print(line)
                    print()
                
                # Footer with update info
                print(f"{COLORS['dim']}─" * 68 + f"{COLORS['reset']}")
                print(f"{COLORS['dim']}Messages received: {message_count}  "
                      f"Last update: {time.strftime('%H:%M:%S')}  "
                      f"Next refresh in {args.refresh_interval:.1f}s{COLORS['reset']}")
                
                # Color legend
                print(f"\n{COLORS['dim']}Color Legend: "
                      f"{COLORS['zero']}·zero  "
                      f"{COLORS['low']}▪low  "
                      f"{COLORS['med_low']}▪med-low  "
                      f"{COLORS['medium']}▪medium  "
                      f"{COLORS['med_high']}▪med-high  "
                      f"{COLORS['high']}▪high{COLORS['reset']}")
                
                last_display_time = now
            
            time.sleep(0.05)  # Small sleep to avoid busy-waiting
            
    except KeyboardInterrupt:
        print(f"\n{COLORS['highlight']}Exiting...{COLORS['reset']}")
    finally:
        sub.close()
        ctx.term()


if __name__ == "__main__":
    main()
