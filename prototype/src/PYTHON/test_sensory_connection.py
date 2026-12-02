#!/usr/bin/env python3
"""
Diagnostic script to test sensory tensor stream connection.
Checks if synthetic_sensory is publishing and if messages can be received.
"""

import argparse
import sys
import time

import msgpack
import zmq


def main():
    parser = argparse.ArgumentParser(
        description="Test connection to synthetic_sensory stream"
    )
    parser.add_argument(
        "--sub-addr",
        type=str,
        default="tcp://127.0.0.1:5556",
        help="ZMQ SUB address to connect (default: tcp://127.0.0.1:5556)",
    )
    parser.add_argument(
        "--timeout",
        type=float,
        default=5.0,
        help="Timeout in seconds to wait for messages (default: 5.0)",
    )
    
    args = parser.parse_args()
    
    print("=" * 80)
    print("SENSORY TENSOR CONNECTION TEST")
    print("=" * 80)
    print(f"Connecting to: {args.sub_addr}")
    print(f"Timeout: {args.timeout}s")
    print("=" * 80)
    
    # Initialize ZMQ
    ctx = zmq.Context()
    sub = ctx.socket(zmq.SUB)
    
    # Set subscription BEFORE connecting (ZMQ best practice)
    sub.setsockopt(zmq.SUBSCRIBE, b"sensory")
    sub.setsockopt(zmq.SUBSCRIBE, b"")  # Also subscribe to all topics for debugging
    
    # Set receive timeout
    sub.setsockopt(zmq.RCVTIMEO, int(args.timeout * 1000))  # milliseconds
    
    try:
        sub.connect(args.sub_addr)
        print(f"✓ Connected to {args.sub_addr}")
    except Exception as e:
        print(f"✗ Failed to connect: {e}")
        print("\nTroubleshooting:")
        print("1. Is synthetic_sensory running?")
        print("2. Is it publishing on the correct address?")
        print("3. Check firewall/network settings")
        return 1
    
    # Give ZMQ time to establish connection
    print("Establishing connection...", end="", flush=True)
    time.sleep(0.5)
    print(" ready!")
    
    print("\nWaiting for messages...")
    print("(Make sure synthetic_sensory is running and publishing)")
    print()
    
    start_time = time.time()
    message_count = 0
    
    try:
        while time.time() - start_time < args.timeout:
            try:
                parts = sub.recv_multipart(zmq.NOBLOCK)
                
                if len(parts) >= 1:
                    topic = parts[0]
                    print(f"✓ Received message on topic: {topic!r}")
                    
                    if len(parts) == 2 and topic == b"sensory":
                        try:
                            msg = msgpack.unpackb(parts[1], raw=False)
                            message_count += 1
                            
                            dims = msg.get("dims", [0, 0, 0])
                            inj_len = len(msg.get("inj", []))
                            t_sec = msg.get("t_sec", 0.0)
                            dt_sec = msg.get("dt_sec", 0.02)
                            meta = msg.get("meta")
                            
                            print(f"  Message #{message_count}:")
                            print(f"    Dims: {dims}")
                            print(f"    Injection array length: {inj_len}")
                            print(f"    Expected length: {dims[0] * dims[1] * dims[2]}")
                            print(f"    Time: {t_sec:.3f}s, dt: {dt_sec:.3f}s")
                            
                            if meta:
                                print(f"    Meta: {meta}")
                            
                            if inj_len == dims[0] * dims[1] * dims[2]:
                                print(f"    ✓ Injection array length matches dimensions")
                            else:
                                print(f"    ✗ Injection array length mismatch!")
                            
                            # Check value range
                            if inj_len > 0:
                                inj = msg.get("inj", [])
                                vmin = min(inj) if inj else 0.0
                                vmax = max(inj) if inj else 0.0
                                print(f"    Value range: [{vmin:.3f}, {vmax:.3f}]")
                            
                            print()
                            
                        except Exception as e:
                            print(f"  ✗ Failed to decode message: {e}")
                            print()
                    else:
                        print(f"  Topic: {topic!r}, Parts: {len(parts)}")
                        print()
                
            except zmq.Again:
                # No message available, continue waiting
                elapsed = time.time() - start_time
                remaining = args.timeout - elapsed
                if remaining > 0:
                    print(f"  Waiting... ({remaining:.1f}s remaining)", end="\r")
                time.sleep(0.1)
            except KeyboardInterrupt:
                print("\n\nInterrupted by user")
                break
    
    except Exception as e:
        print(f"\n✗ Error: {e}")
        return 1
    
    print("\n" + "=" * 80)
    if message_count > 0:
        print(f"✓ SUCCESS: Received {message_count} message(s)")
        print("=" * 80)
        print("\nThe stream is working correctly!")
        print("If the viewer still doesn't work, check:")
        print("1. Viewer is using the correct --sub-addr")
        print("2. Viewer subscription is set correctly")
        return 0
    else:
        print("✗ FAILED: No messages received")
        print("=" * 80)
        print("\nTroubleshooting:")
        print("1. Is synthetic_sensory running?")
        print("   Try: cd src/RUST && cargo run --release --bin synthetic_sensory")
        print()
        print("2. Is it publishing on the correct address?")
        print(f"   Check: synthetic_sensory should use --pub-addr {args.sub_addr}")
        print()
        print("3. ZMQ PUB/SUB note:")
        print("   - Subscribers must connect BEFORE publisher starts sending")
        print("   - Or wait a moment after starting publisher for connection to establish")
        print()
        print("4. Try running this test script while synthetic_sensory is running")
        return 1


if __name__ == "__main__":
    sys.exit(main())
