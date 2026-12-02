#!/bin/bash
# Sensory Tensor ASCII Visualizer - Bash Wrapper
#
# Displays sensory tensor injection values as ASCII matrices in the terminal.
# Updates every 2 seconds or when new messages arrive.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PYTHON_SCRIPT="${SCRIPT_DIR}/sensory_tensor_viewer.py"

# Default values
SUB_ADDR="${SUB_ADDR:-tcp://127.0.0.1:5557}"
REFRESH_INTERVAL="${REFRESH_INTERVAL:-2.0}"
Z_SLICE="${Z_SLICE:-}"
SHOW_ALL="${SHOW_ALL:-false}"
MAX_SLICES="${MAX_SLICES:-5}"

# Parse command-line arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        --sub-addr)
            SUB_ADDR="$2"
            shift 2
            ;;
        --refresh-interval|--interval)
            REFRESH_INTERVAL="$2"
            shift 2
            ;;
        --z-slice)
            Z_SLICE="$2"
            shift 2
            ;;
        --show-all-slices|--all)
            SHOW_ALL="true"
            shift
            ;;
        --max-slices)
            MAX_SLICES="$2"
            shift 2
            ;;
        -h|--help)
            echo "Usage: $0 [OPTIONS]"
            echo ""
            echo "Display sensory tensor injection values as ASCII matrices."
            echo ""
            echo "Options:"
            echo "  --sub-addr ADDR          ZMQ SUB address (default: tcp://127.0.0.1:5556)"
            echo "  --refresh-interval SEC   Refresh interval in seconds (default: 2.0)"
            echo "  --z-slice N              Display specific z-slice"
            echo "  --show-all-slices        Show all z-slices (up to --max-slices)"
            echo "  --max-slices N           Maximum slices to show (default: 5)"
            echo "  -h, --help               Show this help message"
            echo ""
            echo "Examples:"
            echo "  $0                                    # Default: middle slice, 2s refresh"
            echo "  $0 --z-slice 5                        # Show z-slice 5"
            echo "  $0 --show-all-slices --max-slices 3   # Show 3 slices"
            echo "  $0 --refresh-interval 1.0             # Update every 1 second"
            echo ""
            exit 0
            ;;
        *)
            echo "Unknown option: $1" >&2
            echo "Use --help for usage information" >&2
            exit 1
            ;;
    esac
done

# Check if Python script exists
if [[ ! -f "$PYTHON_SCRIPT" ]]; then
    echo "Error: Python script not found: $PYTHON_SCRIPT" >&2
    exit 1
fi

# Check if Python is available
if ! command -v python3 &> /dev/null; then
    echo "Error: python3 not found in PATH" >&2
    exit 1
fi

# Build Python command
PYTHON_CMD="python3 \"$PYTHON_SCRIPT\" --sub-addr \"$SUB_ADDR\" --refresh-interval \"$REFRESH_INTERVAL\""

if [[ -n "$Z_SLICE" ]]; then
    PYTHON_CMD="$PYTHON_CMD --z-slice \"$Z_SLICE\""
fi

if [[ "$SHOW_ALL" == "true" ]]; then
    PYTHON_CMD="$PYTHON_CMD --show-all-slices --max-slices \"$MAX_SLICES\""
fi

# Execute Python script
eval "$PYTHON_CMD"
