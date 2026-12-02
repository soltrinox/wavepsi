#!/usr/bin/env python3
"""
Sensory Tensor ASCII Visualizer

Displays sensory tensor injection values as ASCII matrices in the terminal.
Updates every 2 seconds or when new messages arrive.
"""

import argparse
import sys
import time
from typing import Optional

import msgpack
import numpy as np
import zmq

# ANSI color codes for different intensity levels
COLORS = [
    "\033[0m",      # Reset (black/background)
    "\033[38;5;232m",  # Very dark gray
    "\033[38;5;240m",  # Dark gray
    "\033[38;5;244m",  # Medium gray
    "\033[38;5;248m",  # Light gray
    "\033[38;5;252m",  # Very light gray
    "\033[38;5;255m",  # White
]

# ASCII characters for different intensity levels (darker to brighter)
CHARS = " .:-=+*#%@"


def value_to_char(value: float, vmin: float, vmax: float) -> tuple[str, str]:
    """Convert a scalar value to an ASCII character and color code.
    
    Args:
        value: The scalar value to convert
        vmin: Minimum value in the range
        vmax: Maximum value in the range
        
    Returns:
        Tuple of (color_code, character)
    """
    if vmax <= vmin:
        return COLORS[0], " "
    
    # Normalize to [0, 1]
    normalized = (value - vmin) / (vmax - vmin)
    normalized = max(0.0, min(1.0, normalized))  # Clamp
    
    # Map to character index
    char_idx = int(normalized * (len(CHARS) - 1))
    char = CHARS[char_idx]
    
    # Map to color index (use more colors for better visualization)
    color_idx = int(normalized * (len(COLORS) - 1))
    color = COLORS[color_idx]
    
    return color, char


def display_slice(slice_2d: np.ndarray, z: int, vmin: float, vmax: float, 
                  title: Optional[str] = None) -> str:
    """Display a 2D slice as ASCII art.
    
    Args:
        slice_2d: 2D numpy array (ny, nx)
        z: Z index of this slice
        vmin: Minimum value for scaling
        vmax: Maximum value for scaling
        title: Optional title to display
        
    Returns:
        Formatted string representation
    """
    ny, nx = slice_2d.shape
    lines = []
    
    if title:
        lines.append(f"\n{title}")
    else:
        lines.append(f"\nZ-slice {z}/{slice_2d.shape[0]-1 if len(slice_2d.shape) > 0 else 0}")
    
    lines.append("=" * (nx + 2))
    
    for y in range(ny):
        line = "|"
        for x in range(nx):
            value = float(slice_2d[y, x])
            color, char = value_to_char(value, vmin, vmax)
            line += f"{color}{char}\033[0m"
        line += "|"
        lines.append(line)
    
    lines.append("=" * (nx + 2))
    lines.append(f"Range: [{vmin:.3f}, {vmax:.3f}]")
    
    return "\n".join(lines)


def reshape_tensor(inj: list[float], dims: tuple[int, int, int]) -> np.ndarray:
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


def main():
    parser = argparse.ArgumentParser(
        description="Display sensory tensor injection values as ASCII matrices"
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
        "--z-slice",
        type=int,
        default=None,
        help="Display specific z-slice (default: show middle slice, or all slices)",
    )
    parser.add_argument(
        "--show-all-slices",
        action="store_true",
        help="Show all z-slices (default: show middle slice only)",
    )
    parser.add_argument(
        "--max-slices",
        type=int,
        default=5,
        help="Maximum number of slices to display when --show-all-slices (default: 5)",
    )
    
    args = parser.parse_args()
    
    # Initialize ZMQ
    ctx = zmq.Context()
    sub = ctx.socket(zmq.SUB)
    sub.connect(args.sub_addr)
    sub.setsockopt(zmq.SUBSCRIBE, b"sensory")
    
    print(f"Connected to {args.sub_addr}")
    print(f"Waiting for sensory tensor messages...")
    print(f"Refresh interval: {args.refresh_interval}s")
    print("Press Ctrl+C to exit\n")
    
    last_update = time.time()
    last_tensor: Optional[np.ndarray] = None
    last_dims: Optional[tuple[int, int, int]] = None
    last_meta: Optional[dict] = None
    
    try:
        while True:
            # Check for new messages (non-blocking)
            try:
                sub.setsockopt(zmq.RCVTIMEO, 100)  # 100ms timeout
                parts = sub.recv_multipart()
                if len(parts) == 2 and parts[0] == b"sensory":
                    # Decode message
                    msg = msgpack.unpackb(parts[1], raw=False)
                    
                    dims = tuple(msg["dims"])
                    inj = msg["inj"]
                    t_sec = msg.get("t_sec", 0.0)
                    dt_sec = msg.get("dt_sec", 0.02)
                    meta = msg.get("meta")
                    
                    # Reshape to 3D
                    tensor_3d = reshape_tensor(inj, dims)
                    last_tensor = tensor_3d
                    last_dims = dims
                    last_meta = meta
                    last_update = time.time()
                    
            except zmq.Again:
                # No message received, continue
                pass
            except KeyboardInterrupt:
                break
            except Exception as e:
                print(f"Error receiving message: {e}", file=sys.stderr)
                time.sleep(0.1)
                continue
            
            # Check if it's time to refresh display
            now = time.time()
            if last_tensor is not None and (now - last_update >= args.refresh_interval):
                # Clear screen (ANSI escape code)
                print("\033[2J\033[H", end="")  # Clear and move to top
                
                # Display header
                print("=" * 80)
                print("SENSORY TENSOR VISUALIZER")
                print("=" * 80)
                if last_meta:
                    meta_str = []
                    if "state_idx" in last_meta and last_meta["state_idx"] is not None:
                        meta_str.append(f"State: {last_meta['state_idx']}")
                    if "mod_freq_hz" in last_meta and last_meta["mod_freq_hz"] is not None:
                        meta_str.append(f"Freq: {last_meta['mod_freq_hz']:.3f} Hz")
                    if "amplitude" in last_meta and last_meta["amplitude"] is not None:
                        meta_str.append(f"Amp: {last_meta['amplitude']:.3f}")
                    if meta_str:
                        print(f"Meta: {', '.join(meta_str)}")
                print(f"Dims: {last_dims[0]}x{last_dims[1]}x{last_dims[2]}")
                print(f"Time: {t_sec:.3f}s, dt: {dt_sec:.3f}s")
                print("=" * 80)
                
                # Compute value range for scaling
                vmin = float(np.min(last_tensor))
                vmax = float(np.max(last_tensor))
                
                nz, ny, nx = last_tensor.shape
                
                # Determine which slices to display
                if args.z_slice is not None:
                    # Display specific slice
                    z = max(0, min(nz - 1, args.z_slice))
                    slice_2d = last_tensor[z, :, :]
                    print(display_slice(slice_2d, z, vmin, vmax, f"Z-slice {z}"))
                elif args.show_all_slices:
                    # Display multiple slices
                    num_slices = min(args.max_slices, nz)
                    step = max(1, nz // num_slices) if nz > 1 else 1
                    for i in range(0, nz, step):
                        if i >= num_slices * step:
                            break
                        z = min(i, nz - 1)
                        slice_2d = last_tensor[z, :, :]
                        print(display_slice(slice_2d, z, vmin, vmax))
                else:
                    # Display middle slice
                    z = nz // 2
                    slice_2d = last_tensor[z, :, :]
                    print(display_slice(slice_2d, z, vmin, vmax, f"Z-slice {z} (middle)"))
                
                print(f"\nLegend: {CHARS[0]} (min) -> {CHARS[-1]} (max)")
                print(f"Last update: {time.strftime('%H:%M:%S')}")
                print("\n" + "=" * 80)
                
                # Reset update time
                last_update = now
            
            # Small sleep to avoid busy-waiting
            time.sleep(0.1)
            
    except KeyboardInterrupt:
        print("\n\nExiting...")
    finally:
        sub.close()
        ctx.term()


if __name__ == "__main__":
    main()
