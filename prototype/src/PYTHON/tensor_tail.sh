#!/bin/bash
#
# TENSOR TAIL - Streaming Synthetic Sensory Data Monitor
#
# Tails the tensor qualia generator, displaying each tensor as it's created.
# Like 'tail -f' but for synthetic sensory tensor streams.
#
# Usage:
#   ./tensor_tail.sh [OPTIONS]
#
# Options:
#   --sub-addr ADDR    ZMQ SUB address (default: tcp://127.0.0.1:5556)
#   -n, --count N      Show only N frames then exit
#   --no-heatmap       Disable mini heatmap (faster)
#   --json             Output as JSON for piping
#   -q, --quiet        Minimal output (one line per frame)
#   -h, --help         Show help
#

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PYTHON_SCRIPT="${SCRIPT_DIR}/tensor_tail.py"

# Colors
RESET="\033[0m"
CYAN="\033[38;5;45m"
GREEN="\033[38;5;82m"
RED="\033[38;5;196m"
DIM="\033[2m"

# Defaults
SUB_ADDR="${SUB_ADDR:-tcp://127.0.0.1:5557}"
COUNT=""
NO_HEATMAP=""
JSON_MODE=""
QUIET=""

print_banner() {
    echo -e "${CYAN}"
    cat << 'BANNER'
╔══════════════════════════════════════════════════════════════════════╗
║                                                                      ║
║   ████████╗███████╗███╗   ██╗███████╗ ██████╗ ██████╗                ║
║   ╚══██╔══╝██╔════╝████╗  ██║██╔════╝██╔═══██╗██╔══██╗               ║
║      ██║   █████╗  ██╔██╗ ██║███████╗██║   ██║██████╔╝               ║
║      ██║   ██╔══╝  ██║╚██╗██║╚════██║██║   ██║██╔══██╗               ║
║      ██║   ███████╗██║ ╚████║███████║╚██████╔╝██║  ██║               ║
║      ╚═╝   ╚══════╝╚═╝  ╚═══╝╚══════╝ ╚═════╝ ╚═╝  ╚═╝               ║
║                                                                      ║
║              TAIL - Stream Synthetic Sensory Data                    ║
║                                                                      ║
╚══════════════════════════════════════════════════════════════════════╝
BANNER
    echo -e "${RESET}"
}

show_help() {
    print_banner
    cat << HELP
${CYAN}TENSOR TAIL${RESET} - Stream synthetic sensory tensor data to terminal

${GREEN}USAGE:${RESET}
    $0 [OPTIONS]

${GREEN}OPTIONS:${RESET}
    --sub-addr ADDR    ZMQ SUB address (default: tcp://127.0.0.1:5556)
    -n, --count N      Show only N frames then exit
    --no-heatmap       Disable mini heatmap (faster output)
    --json             Output as JSON (for piping to jq, etc.)
    -q, --quiet        Minimal output - one line per frame
    -h, --help         Show this help message

${GREEN}EXAMPLES:${RESET}
    $0                           # Stream with full display
    $0 -n 10                     # Show 10 frames then exit
    $0 --quiet                   # One-line-per-frame mode
    $0 --json | jq '.amplitude'  # Pipe to jq for processing
    $0 --no-heatmap              # Text-only (faster)

${GREEN}OUTPUT MODES:${RESET}
    Default:    Full frame display with heatmap, stats, amplitude bar
    --quiet:    One line per frame: [0001] t=1.00s dims=32x24x16 amp=0.3000
    --json:     Full JSON object per frame (for piping)

${GREEN}WHAT YOU'LL SEE:${RESET}
    Each tensor frame from the synthetic_sensory generator:
    - Timestamp and frame number
    - Simulation time (t) and timestep (dt)
    - Statistics: min, max, mean, active voxels
    - Metadata: amplitude, frequency, state index
    - Mini heatmap of middle z-slice

${DIM}Requires: synthetic_sensory running and publishing on "sensory" topic${RESET}

HELP
    exit 0
}

# Parse arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        --sub-addr)
            SUB_ADDR="$2"
            shift 2
            ;;
        -n|--count)
            COUNT="--count $2"
            shift 2
            ;;
        --no-heatmap)
            NO_HEATMAP="--no-heatmap"
            shift
            ;;
        --json)
            JSON_MODE="--json"
            shift
            ;;
        -q|--quiet)
            QUIET="--quiet"
            shift
            ;;
        -h|--help)
            show_help
            ;;
        *)
            echo -e "${RED}Unknown option: $1${RESET}" >&2
            echo "Use --help for usage" >&2
            exit 1
            ;;
    esac
done

# Check Python script exists
if [[ ! -f "$PYTHON_SCRIPT" ]]; then
    echo -e "${RED}Error: Python script not found: $PYTHON_SCRIPT${RESET}" >&2
    exit 1
fi

# Check Python and dependencies
if ! command -v python3 &> /dev/null; then
    echo -e "${RED}Error: python3 not found${RESET}" >&2
    exit 1
fi

for dep in zmq msgpack numpy; do
    if ! python3 -c "import $dep" &> /dev/null; then
        echo -e "${RED}Missing dependency: $dep${RESET}" >&2
        echo "Install with: pip install pyzmq msgpack numpy" >&2
        exit 1
    fi
done

# Build and run command
CMD="python3 \"$PYTHON_SCRIPT\" --sub-addr \"$SUB_ADDR\""
[[ -n "$COUNT" ]] && CMD="$CMD $COUNT"
[[ -n "$NO_HEATMAP" ]] && CMD="$CMD $NO_HEATMAP"
[[ -n "$JSON_MODE" ]] && CMD="$CMD $JSON_MODE"
[[ -n "$QUIET" ]] && CMD="$CMD $QUIET"

# Execute
eval "$CMD"
