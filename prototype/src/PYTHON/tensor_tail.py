#!/usr/bin/env python3
"""
Tensor Tail - Stream Synthetic Sensory Data to Terminal

Tails the tensor qualia generator, displaying each tensor as it's created.
Shows streaming synthetic sensory data in real-time with compact visualization.

Features:
- Real-time streaming (displays each message as it arrives)
- Compact single-frame display per tensor
- Amplitude wave visualization
- Mini heatmap for quick visual inspection
- JSON mode for piping to other tools
"""

import argparse
import sys
import time
from datetime import datetime
from typing import Optional

import msgpack
import numpy as np
import zmq

# ANSI Colors
RESET = "\033[0m"
BOLD = "\033[1m"
DIM = "\033[2m"

# Intensity colors
C_ZERO = "\033[38;5;236m"
C_LOW = "\033[38;5;24m"
C_MEDLOW = "\033[38;5;30m"
C_MED = "\033[38;5;34m"
C_MEDHIGH = "\033[38;5;214m"
C_HIGH = "\033[38;5;196m"

# UI colors
C_HEADER = "\033[38;5;45m"
C_TIME = "\033[38;5;141m"
C_VALUE = "\033[38;5;255m"
C_BORDER = "\033[38;5;240m"

# Block characters for mini heatmap
BLOCKS = " ░▒▓█"


def get_block_char(value: float, vmax: float) -> str:
    """Get block character for value."""
    if vmax <= 0:
        return BLOCKS[0]
    normalized = min(1.0, max(0.0, value / vmax))
    idx = int(normalized * (len(BLOCKS) - 1))
    return BLOCKS[idx]


def get_color_for_value(value: float, vmax: float) -> str:
    """Get ANSI color for value."""
    if vmax <= 0:
        return C_ZERO
    normalized = min(1.0, max(0.0, value / vmax))
    if normalized < 0.01:
        return C_ZERO
    elif normalized < 0.25:
        return C_LOW
    elif normalized < 0.50:
        return C_MEDLOW
    elif normalized < 0.75:
        return C_MED
    elif normalized < 0.90:
        return C_MEDHIGH
    else:
        return C_HIGH


def create_mini_heatmap(tensor: np.ndarray, width: int = 32, height: int = 8) -> str:
    """Create a mini heatmap visualization of the tensor.
    
    Samples the middle z-slice and downscales to fit display width.
    """
    nz, ny, nx = tensor.shape
    
    # Get middle z-slice
    z_mid = nz // 2
    slice_2d = tensor[z_mid, :, :]
    
    # Downsample to fit display
    y_step = max(1, ny // height)
    x_step = max(1, nx // width)
    
    vmax = float(np.max(tensor))
    
    lines = []
    for y in range(0, min(ny, height * y_step), y_step):
        line = ""
        for x in range(0, min(nx, width * x_step), x_step):
            val = float(slice_2d[y, x])
            color = get_color_for_value(val, vmax)
            char = get_block_char(val, vmax)
            line += f"{color}{char}{RESET}"
        lines.append(line)
    
    return "\n".join(lines)


def create_amplitude_bar(amplitude: float, width: int = 40) -> str:
    """Create an amplitude visualization bar."""
    # Normalize amplitude (typically in range 0-1)
    normalized = min(1.0, max(0.0, amplitude))
    filled = int(normalized * width)
    
    bar = ""
    for i in range(width):
        if i < filled:
            # Color gradient from blue to red
            progress = i / width
            if progress < 0.25:
                bar += f"{C_LOW}█{RESET}"
            elif progress < 0.50:
                bar += f"{C_MEDLOW}█{RESET}"
            elif progress < 0.75:
                bar += f"{C_MED}█{RESET}"
            elif progress < 0.90:
                bar += f"{C_MEDHIGH}█{RESET}"
            else:
                bar += f"{C_HIGH}█{RESET}"
        else:
            bar += f"{C_ZERO}░{RESET}"
    
    return bar


def format_tensor_frame(msg: dict, frame_num: int, show_heatmap: bool = True) -> str:
    """Format a single tensor frame for display."""
    dims = tuple(msg.get("dims", [32, 24, 16]))
    t_sec = msg.get("t_sec", 0.0)
    dt_sec = msg.get("dt_sec", 1.0)
    inj = msg.get("inj", [])
    meta = msg.get("meta", {}) or {}
    
    # Calculate statistics
    inj_arr = np.array(inj, dtype=np.float32)
    min_val = float(np.min(inj_arr)) if len(inj_arr) > 0 else 0.0
    max_val = float(np.max(inj_arr)) if len(inj_arr) > 0 else 0.0
    mean_val = float(np.mean(inj_arr)) if len(inj_arr) > 0 else 0.0
    nonzero = int(np.sum(inj_arr > 0.001))
    
    # Get metadata
    amplitude = meta.get("amplitude")
    mod_freq = meta.get("mod_freq_hz")
    state_idx = meta.get("state_idx")
    
    # Build output
    lines = []
    
    # Header
    timestamp = datetime.now().strftime("%H:%M:%S.%f")[:-3]
    lines.append(f"{C_HEADER}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━{RESET}")
    lines.append(f"{C_TIME}[{timestamp}]{RESET} {C_HEADER}Frame #{frame_num}{RESET} │ "
                f"{C_VALUE}t={t_sec:.2f}s{RESET} │ "
                f"{DIM}dt={dt_sec:.3f}s{RESET} │ "
                f"{DIM}dims={dims[0]}×{dims[1]}×{dims[2]}{RESET}")
    
    # Statistics line
    lines.append(f"  {C_BORDER}├{RESET} Stats: "
                f"min={C_LOW}{min_val:.4f}{RESET} "
                f"max={C_HIGH}{max_val:.4f}{RESET} "
                f"μ={C_MED}{mean_val:.4f}{RESET} "
                f"active={nonzero}/{len(inj)}")
    
    # Metadata line (if present)
    if amplitude is not None or mod_freq is not None:
        meta_parts = []
        if amplitude is not None:
            meta_parts.append(f"amp={amplitude:.4f}")
        if mod_freq is not None:
            meta_parts.append(f"freq={mod_freq:.2f}Hz")
        if state_idx is not None:
            meta_parts.append(f"state={state_idx}")
        lines.append(f"  {C_BORDER}├{RESET} Meta: {C_TIME}{' │ '.join(meta_parts)}{RESET}")
    
    # Amplitude bar (if amplitude present)
    if amplitude is not None:
        bar = create_amplitude_bar(amplitude)
        lines.append(f"  {C_BORDER}├{RESET} Amplitude: [{bar}] {amplitude:.3f}")
    
    # Mini heatmap
    if show_heatmap and len(inj) > 0:
        nx, ny, nz = dims
        tensor = np.array(inj, dtype=np.float32).reshape((nx, ny, nz), order='C')
        tensor = np.transpose(tensor, (2, 1, 0))  # (nz, ny, nx)
        
        lines.append(f"  {C_BORDER}└{RESET} Z-slice {nz//2} heatmap:")
        heatmap = create_mini_heatmap(tensor, width=40, height=6)
        for hline in heatmap.split("\n"):
            lines.append(f"     {hline}")
    
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(
        description="Tail the synthetic sensory tensor stream",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  %(prog)s                          # Default: tail with heatmap
  %(prog)s --no-heatmap             # Text-only mode (faster)
  %(prog)s --json                   # JSON output for piping
  %(prog)s --count 10               # Show only 10 frames then exit
  %(prog)s -f                       # Follow mode (default)
"""
    )
    parser.add_argument(
        "--sub-addr",
        type=str,
        default="tcp://127.0.0.1:5557",
        help="ZMQ SUB address (default: tcp://127.0.0.1:5557 - synthetic_sensory pub)"
    )
    parser.add_argument(
        "-f", "--follow",
        action="store_true",
        default=True,
        help="Follow mode - keep streaming (default: true)"
    )
    parser.add_argument(
        "-n", "--count",
        type=int,
        default=0,
        help="Number of frames to show (0 = unlimited)"
    )
    parser.add_argument(
        "--no-heatmap",
        action="store_true",
        help="Disable mini heatmap (faster output)"
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="Output as JSON (for piping)"
    )
    parser.add_argument(
        "-q", "--quiet",
        action="store_true",
        help="Quiet mode - minimal output"
    )
    
    args = parser.parse_args()
    
    # Initialize ZMQ
    ctx = zmq.Context()
    sub = ctx.socket(zmq.SUB)
    sub.connect(args.sub_addr)
    sub.setsockopt(zmq.SUBSCRIBE, b"sensory")
    
    if not args.json and not args.quiet:
        print(f"{C_HEADER}╔══════════════════════════════════════════════════════════════════════╗{RESET}")
        print(f"{C_HEADER}║  TENSOR TAIL - Streaming Synthetic Sensory Data                     ║{RESET}")
        print(f"{C_HEADER}╚══════════════════════════════════════════════════════════════════════╝{RESET}")
        print(f"{DIM}Connected to {args.sub_addr}{RESET}")
        print(f"{DIM}Waiting for tensors... (Ctrl+C to exit){RESET}")
        print()
    
    frame_num = 0
    
    try:
        while True:
            # Check count limit
            if args.count > 0 and frame_num >= args.count:
                break
            
            # Receive message (blocking)
            try:
                parts = sub.recv_multipart()
                if len(parts) != 2 or parts[0] != b"sensory":
                    continue
                
                msg = msgpack.unpackb(parts[1], raw=False)
                frame_num += 1
                
                if args.json:
                    # JSON output mode
                    import json
                    # Add frame number and timestamp
                    msg["_frame"] = frame_num
                    msg["_timestamp"] = datetime.now().isoformat()
                    print(json.dumps(msg))
                    sys.stdout.flush()
                elif args.quiet:
                    # Quiet mode - one line per frame
                    dims = msg.get("dims", [0, 0, 0])
                    t_sec = msg.get("t_sec", 0)
                    amp = (msg.get("meta") or {}).get("amplitude", 0)
                    print(f"[{frame_num:04d}] t={t_sec:.2f}s dims={dims[0]}x{dims[1]}x{dims[2]} amp={amp:.4f}")
                    sys.stdout.flush()
                else:
                    # Full display mode
                    output = format_tensor_frame(msg, frame_num, show_heatmap=not args.no_heatmap)
                    print(output)
                    print()
                    sys.stdout.flush()
                    
            except zmq.Again:
                continue
            except KeyboardInterrupt:
                break
                
    except KeyboardInterrupt:
        pass
    finally:
        if not args.json and not args.quiet:
            print(f"\n{C_TIME}Received {frame_num} frames{RESET}")
        sub.close()
        ctx.term()


if __name__ == "__main__":
    main()
