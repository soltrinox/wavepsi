#!/bin/bash
#
# TENSOR GRID VIEWER - Interactive BASH Interface
#
# Displays sensory tensor injection values as a grid with distinct numeric values,
# updating every 2 seconds to observe slow changes from the 1-second synthesizer.
#
# Usage:
#   ./tensor_grid_viewer.sh [OPTIONS]
#
# Options:
#   --sub-addr ADDR          ZMQ SUB address (default: tcp://127.0.0.1:5556)
#   --refresh-interval SEC   Refresh interval in seconds (default: 2.0)
#   --num-slices N           Number of z-slices to display (default: 3)
#   --no-clear               Don't clear screen between updates
#   -h, --help               Show this help message
#
# Examples:
#   ./tensor_grid_viewer.sh                          # Default: 3 slices, 2s refresh
#   ./tensor_grid_viewer.sh --num-slices 5          # Show 5 z-slices
#   ./tensor_grid_viewer.sh --refresh-interval 1.0  # Update every 1 second
#

set -e

# Script location
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PYTHON_SCRIPT="${SCRIPT_DIR}/tensor_grid_visualizer.py"

# ANSI colors
RESET="\033[0m"
BOLD="\033[1m"
RED="\033[38;5;196m"
GREEN="\033[38;5;82m"
CYAN="\033[38;5;45m"
YELLOW="\033[38;5;226m"
DIM="\033[2m"

# Default values
SUB_ADDR="${SUB_ADDR:-tcp://127.0.0.1:5557}"
REFRESH_INTERVAL="${REFRESH_INTERVAL:-2.0}"
NUM_SLICES="${NUM_SLICES:-3}"
NO_CLEAR=""

# Print colored message
log_info() {
    echo -e "${CYAN}[INFO]${RESET} $1"
}

log_error() {
    echo -e "${RED}[ERROR]${RESET} $1" >&2
}

log_success() {
    echo -e "${GREEN}[OK]${RESET} $1"
}

# Print banner
print_banner() {
    echo -e "${CYAN}"
    cat << 'EOF'
╔══════════════════════════════════════════════════════════════════════╗
║                                                                      ║
║     ████████╗███████╗███╗   ██╗███████╗ ██████╗ ██████╗              ║
║     ╚══██╔══╝██╔════╝████╗  ██║██╔════╝██╔═══██╗██╔══██╗             ║
║        ██║   █████╗  ██╔██╗ ██║███████╗██║   ██║██████╔╝             ║
║        ██║   ██╔══╝  ██║╚██╗██║╚════██║██║   ██║██╔══██╗             ║
║        ██║   ███████╗██║ ╚████║███████║╚██████╔╝██║  ██║             ║
║        ╚═╝   ╚══════╝╚═╝  ╚═══╝╚══════╝ ╚═════╝ ╚═╝  ╚═╝             ║
║                                                                      ║
║              GRID VIEWER - Synthetic Sensory Monitor                 ║
║        Observe tensor values updating from 1-second stream           ║
║                                                                      ║
╚══════════════════════════════════════════════════════════════════════╝
EOF
    echo -e "${RESET}"
}

# Show help
show_help() {
    print_banner
    echo -e "${BOLD}TENSOR GRID VIEWER${RESET}"
    echo ""
    echo "Display sensory tensor injection values as a grid with distinct numeric"
    echo "values. Updates every 2 seconds to observe slow changes from the"
    echo "1-second synthesizer update rate."
    echo ""
    echo -e "${BOLD}USAGE:${RESET}"
    echo "    $0 [OPTIONS]"
    echo ""
    echo -e "${BOLD}OPTIONS:${RESET}"
    echo "    --sub-addr ADDR          ZMQ SUB address (default: tcp://127.0.0.1:5556)"
    echo "    --refresh-interval SEC   Refresh interval in seconds (default: 2.0)"
    echo "    --num-slices N           Number of z-slices to display (default: 3)"
    echo "    --no-clear               Don't clear screen between updates"
    echo "    -h, --help               Show this help message"
    echo ""
    echo -e "${BOLD}EXAMPLES:${RESET}"
    echo "    $0                                    # Default settings"
    echo "    $0 --num-slices 5                    # Show 5 z-slices"
    echo "    $0 --refresh-interval 1.0            # Update every 1 second"
    echo "    $0 --sub-addr tcp://192.168.1.10:5556  # Remote address"
    echo ""
    echo -e "${BOLD}UNDERSTANDING THE DISPLAY:${RESET}"
    echo ""
    echo "  The visualizer shows a grid of tensor values from the synthetic sensory"
    echo "  stream. Since the synthesizer updates every 1 second and the display"
    echo "  refreshes every 2 seconds, you'll observe:"
    echo ""
    echo "    1. SLOW WAVE PATTERN - Sinusoidal amplitude modulation creates a"
    echo "       'breathing' effect with intensity rising and falling."
    echo ""
    echo "    2. GRADIENT DRIFT - If gradient mode is enabled, you'll see a"
    echo "       linear ramp whose intensity varies over time."
    echo ""
    echo "    3. SPATIAL COHERENCE - Neighboring voxels have similar values,"
    echo "       creating smooth visual contours."
    echo ""
    echo -e "${BOLD}COLOR LEGEND:${RESET}"
    echo -e "    ${DIM}·${RESET}  zero/near-zero values"
    echo -e "    \033[38;5;24m▪${RESET}  low values"
    echo -e "    \033[38;5;30m▪${RESET}  medium-low values"
    echo -e "    \033[38;5;34m▪${RESET}  medium values"
    echo -e "    \033[38;5;214m▪${RESET}  medium-high values"
    echo -e "    \033[38;5;196m▪${RESET}  high values"
    echo ""
    echo -e "${BOLD}REQUIREMENTS:${RESET}"
    echo "    - Python 3.8+"
    echo "    - pyzmq, msgpack, numpy (pip install pyzmq msgpack numpy)"
    echo "    - Running synthetic_sensory process publishing on sensory topic"
    echo ""
    exit 0
}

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
        --num-slices|--slices)
            NUM_SLICES="$2"
            shift 2
            ;;
        --no-clear)
            NO_CLEAR="--no-clear"
            shift
            ;;
        -h|--help)
            show_help
            ;;
        *)
            log_error "Unknown option: $1"
            echo "Use --help for usage information"
            exit 1
            ;;
    esac
done

# Check requirements
check_requirements() {
    log_info "Checking requirements..."
    
    # Check Python
    if ! command -v python3 &> /dev/null; then
        log_error "python3 not found in PATH"
        echo "Please install Python 3.8 or later"
        exit 1
    fi
    
    PYTHON_VERSION=$(python3 -c 'import sys; print(f"{sys.version_info.major}.{sys.version_info.minor}")')
    log_success "Python $PYTHON_VERSION found"
    
    # Check Python dependencies
    MISSING_DEPS=""
    for dep in zmq msgpack numpy; do
        if ! python3 -c "import $dep" &> /dev/null; then
            MISSING_DEPS="$MISSING_DEPS $dep"
        fi
    done
    
    if [[ -n "$MISSING_DEPS" ]]; then
        log_error "Missing Python dependencies:$MISSING_DEPS"
        echo ""
        echo "Install them with:"
        echo "    pip install pyzmq msgpack numpy"
        echo ""
        exit 1
    fi
    log_success "All Python dependencies found"
    
    # Check script exists
    if [[ ! -f "$PYTHON_SCRIPT" ]]; then
        log_error "Python script not found: $PYTHON_SCRIPT"
        exit 1
    fi
    log_success "Visualizer script found"
}

# Main entry point
main() {
    print_banner
    
    check_requirements
    
    echo ""
    log_info "Configuration:"
    echo "    SUB Address:      $SUB_ADDR"
    echo "    Refresh Interval: ${REFRESH_INTERVAL}s"
    echo "    Z-Slices:         $NUM_SLICES"
    echo ""
    
    log_info "Starting tensor grid visualizer..."
    log_info "Press Ctrl+C to exit"
    echo ""
    
    # Build command
    CMD="python3 \"$PYTHON_SCRIPT\""
    CMD="$CMD --sub-addr \"$SUB_ADDR\""
    CMD="$CMD --refresh-interval \"$REFRESH_INTERVAL\""
    CMD="$CMD --num-slices \"$NUM_SLICES\""
    
    if [[ -n "$NO_CLEAR" ]]; then
        CMD="$CMD $NO_CLEAR"
    fi
    
    # Execute
    eval "$CMD"
}

# Trap Ctrl+C for clean exit
trap 'echo -e "\n${YELLOW}Interrupted by user${RESET}"; exit 0' INT

# Run main
main
