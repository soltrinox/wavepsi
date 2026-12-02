#!/bin/bash
#
# TENSOR WATCH - Pure BASH Interactive Tensor Visualizer
#
# Monitors the synthetic_sensory ZMQ stream and displays tensor data
# as an ASCII grid, updating every 2 seconds.
#
# This script uses a Python one-liner for ZMQ communication but displays
# results using pure BASH for formatting.
#
# Requirements:
#   - Python 3 with pyzmq and msgpack
#   - A running synthetic_sensory process
#

set -e

# Configuration
SUB_ADDR="${SUB_ADDR:-tcp://127.0.0.1:5556}"
REFRESH_INTERVAL="${REFRESH_INTERVAL:-2}"
NUM_SLICES="${NUM_SLICES:-3}"
LOG_FILE="${LOG_FILE:-/tmp/tensor_watch.log}"

# ANSI Colors
RESET="\033[0m"
BOLD="\033[1m"
DIM="\033[2m"
BLINK="\033[5m"

# Color codes for intensity
C_ZERO="\033[38;5;236m"
C_LOW="\033[38;5;24m"
C_MEDLOW="\033[38;5;30m"
C_MED="\033[38;5;34m"
C_MEDHIGH="\033[38;5;214m"
C_HIGH="\033[38;5;196m"

# UI Colors
C_HEADER="\033[38;5;45m"
C_BORDER="\033[38;5;240m"
C_VALUE="\033[38;5;255m"
C_HIGHLIGHT="\033[38;5;226m"
C_TIME="\033[38;5;141m"

# Characters for intensity visualization
CHAR_ZERO="·"
CHAR_LOW="░"
CHAR_MED="▒"
CHAR_HIGH="▓"
CHAR_MAX="█"

# Print banner
print_banner() {
    clear
    echo -e "${C_HEADER}"
    cat << 'BANNER'
┏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃                                                                    ┃
┃   ████████╗███████╗███╗   ██╗███████╗ ██████╗ ██████╗              ┃
┃   ╚══██╔══╝██╔════╝████╗  ██║██╔════╝██╔═══██╗██╔══██╗             ┃
┃      ██║   █████╗  ██╔██╗ ██║███████╗██║   ██║██████╔╝             ┃
┃      ██║   ██╔══╝  ██║╚██╗██║╚════██║██║   ██║██╔══██╗             ┃
┃      ██║   ███████╗██║ ╚████║███████║╚██████╔╝██║  ██║             ┃
┃      ╚═╝   ╚══════╝╚═╝  ╚═══╝╚══════╝ ╚═════╝ ╚═╝  ╚═╝             ┃
┃                                                                    ┃
┃        WATCH - Real-time Synthetic Sensory Monitor                 ┃
┃                                                                    ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
BANNER
    echo -e "${RESET}"
}

# Print status bar
print_status() {
    local msg_count="$1"
    local last_time="$2"
    local amplitude="${3:-0}"
    
    echo -e "${C_TIME}┌─────────────────────────────────────────────────────────────────┐${RESET}"
    printf "${C_TIME}│ %-63s │${RESET}\n" "Address: $SUB_ADDR"
    printf "${C_TIME}│ %-63s │${RESET}\n" "Refresh: ${REFRESH_INTERVAL}s | Messages: ${msg_count} | Time: ${last_time}"
    
    # Amplitude bar
    if [[ "$amplitude" != "0" ]]; then
        local amp_int=$(echo "$amplitude * 50" | bc 2>/dev/null || echo "25")
        amp_int=${amp_int%.*}
        amp_int=$((amp_int > 50 ? 50 : amp_int))
        amp_int=$((amp_int < 0 ? 0 : amp_int))
        
        local bar=""
        for ((i=0; i<50; i++)); do
            if ((i < amp_int)); then
                bar="${bar}█"
            else
                bar="${bar}░"
            fi
        done
        printf "${C_TIME}│ Amplitude: ${C_HIGHLIGHT}[${bar}]${C_TIME} %.3f │${RESET}\n" "$amplitude"
    fi
    
    echo -e "${C_TIME}└─────────────────────────────────────────────────────────────────┘${RESET}"
}

# Get color for value
get_color() {
    local value="$1"
    local max="${2:-1.0}"
    
    if [[ -z "$value" ]] || [[ "$value" == "null" ]]; then
        echo "$C_ZERO"
        return
    fi
    
    # Use bc for float comparison
    local normalized=$(echo "scale=2; $value / $max" | bc 2>/dev/null || echo "0")
    
    if (( $(echo "$normalized < 0.01" | bc -l 2>/dev/null || echo "1") )); then
        echo "$C_ZERO"
    elif (( $(echo "$normalized < 0.25" | bc -l 2>/dev/null || echo "0") )); then
        echo "$C_LOW"
    elif (( $(echo "$normalized < 0.50" | bc -l 2>/dev/null || echo "0") )); then
        echo "$C_MEDLOW"
    elif (( $(echo "$normalized < 0.75" | bc -l 2>/dev/null || echo "0") )); then
        echo "$C_MED"
    elif (( $(echo "$normalized < 0.90" | bc -l 2>/dev/null || echo "0") )); then
        echo "$C_MEDHIGH"
    else
        echo "$C_HIGH"
    fi
}

# Format float value for display
format_float() {
    local value="$1"
    local width="${2:-6}"
    
    if [[ -z "$value" ]] || [[ "$value" == "null" ]] || [[ "$value" == "0" ]]; then
        printf "%${width}s" "·"
    else
        printf "%${width}.3f" "$value"
    fi
}

# Display a single z-slice as a grid
display_slice() {
    local z_index="$1"
    local data_json="$2"
    local dims="$3"
    local max_val="$4"
    
    # Parse dimensions
    local nx=$(echo "$dims" | jq '.[0]' 2>/dev/null || echo "32")
    local ny=$(echo "$dims" | jq '.[1]' 2>/dev/null || echo "24")
    local nz=$(echo "$dims" | jq '.[2]' 2>/dev/null || echo "16")
    
    echo -e "${C_HEADER}╔═══════════════════════════════════════════════════════════════╗${RESET}"
    printf "${C_HEADER}║ Z-Slice %2d / %2d  (Grid: %dx%dx%d)                               ║${RESET}\n" "$z_index" "$((nz-1))" "$nx" "$ny" "$nz"
    echo -e "${C_HEADER}╠═══════════════════════════════════════════════════════════════╣${RESET}"
    
    # Sample grid (8x6 display)
    local display_cols=8
    local display_rows=6
    local col_step=$((nx / display_cols))
    local row_step=$((ny / display_rows))
    
    col_step=$((col_step < 1 ? 1 : col_step))
    row_step=$((row_step < 1 ? 1 : row_step))
    
    # Header row with column indices
    printf "${C_BORDER}║ y\\x "
    for ((x=0; x<display_cols; x++)); do
        local xi=$((x * col_step))
        printf "${DIM}%6d " "$xi"
    done
    printf "${C_BORDER}║${RESET}\n"
    
    echo -e "${C_BORDER}║───────────────────────────────────────────────────────────────║${RESET}"
    
    # Data rows
    for ((y=0; y<display_rows; y++)); do
        local yi=$((y * row_step))
        printf "${C_BORDER}║${DIM}%4d " "$yi"
        
        for ((x=0; x<display_cols; x++)); do
            local xi=$((x * col_step))
            # Calculate linear index: idx = x + nx * (y + ny * z)
            local idx=$((xi + nx * (yi + ny * z_index)))
            
            # Get value from JSON array
            local val=$(echo "$data_json" | jq ".[$idx]" 2>/dev/null || echo "0")
            
            # Get color and format
            local color=$(get_color "$val" "$max_val")
            printf "${color}%6.3f ${RESET}" "$val"
        done
        
        printf "${C_BORDER}║${RESET}\n"
    done
    
    echo -e "${C_HEADER}╚═══════════════════════════════════════════════════════════════╝${RESET}"
}

# Fetch one message from ZMQ and format as JSON
fetch_tensor() {
    python3 << 'PYEOF'
import zmq
import msgpack
import json
import sys

try:
    ctx = zmq.Context()
    sub = ctx.socket(zmq.SUB)
    sub.connect("${SUB_ADDR}")
    sub.setsockopt(zmq.SUBSCRIBE, b"sensory")
    sub.setsockopt(zmq.RCVTIMEO, 5000)  # 5 second timeout
    
    parts = sub.recv_multipart()
    if len(parts) == 2 and parts[0] == b"sensory":
        msg = msgpack.unpackb(parts[1], raw=False)
        result = {
            "dims": msg.get("dims", [32, 24, 16]),
            "t_sec": msg.get("t_sec", 0),
            "dt_sec": msg.get("dt_sec", 1.0),
            "inj": msg.get("inj", []),
            "amplitude": msg.get("meta", {}).get("amplitude") if msg.get("meta") else None,
            "mod_freq_hz": msg.get("meta", {}).get("mod_freq_hz") if msg.get("meta") else None,
        }
        # Calculate min/max
        inj = result["inj"]
        if inj:
            result["min_val"] = min(inj)
            result["max_val"] = max(inj)
            result["mean_val"] = sum(inj) / len(inj)
        print(json.dumps(result))
    
    sub.close()
    ctx.term()
except Exception as e:
    print(json.dumps({"error": str(e)}), file=sys.stderr)
    sys.exit(1)
PYEOF
}

# Main loop
main() {
    local msg_count=0
    
    print_banner
    
    echo -e "${C_HIGHLIGHT}Connecting to $SUB_ADDR...${RESET}"
    echo -e "${DIM}Waiting for messages (refresh every ${REFRESH_INTERVAL}s)...${RESET}"
    echo ""
    
    while true; do
        # Fetch tensor data
        local tensor_json
        tensor_json=$(SUB_ADDR="$SUB_ADDR" fetch_tensor 2>/dev/null)
        
        if [[ -z "$tensor_json" ]] || [[ "$tensor_json" == *"error"* ]]; then
            echo -e "${DIM}Waiting for data...${RESET}"
            sleep "$REFRESH_INTERVAL"
            continue
        fi
        
        msg_count=$((msg_count + 1))
        
        # Clear screen and redraw
        clear
        print_banner
        
        # Extract data from JSON
        local dims=$(echo "$tensor_json" | jq '.dims')
        local inj=$(echo "$tensor_json" | jq '.inj')
        local t_sec=$(echo "$tensor_json" | jq '.t_sec')
        local amplitude=$(echo "$tensor_json" | jq '.amplitude // 0')
        local max_val=$(echo "$tensor_json" | jq '.max_val // 1.0')
        local min_val=$(echo "$tensor_json" | jq '.min_val // 0')
        local mean_val=$(echo "$tensor_json" | jq '.mean_val // 0')
        
        # Print status
        print_status "$msg_count" "$(date '+%H:%M:%S')" "$amplitude"
        
        echo ""
        printf "${C_VALUE}Statistics: Min: %.4f | Max: %.4f | Mean: %.4f${RESET}\n" "$min_val" "$max_val" "$mean_val"
        echo ""
        
        # Get dimensions
        local nx=$(echo "$dims" | jq '.[0]')
        local ny=$(echo "$dims" | jq '.[1]')
        local nz=$(echo "$dims" | jq '.[2]')
        
        # Determine which slices to show
        if ((NUM_SLICES >= nz)); then
            # Show all slices
            for ((z=0; z<nz; z++)); do
                display_slice "$z" "$inj" "$dims" "$max_val"
                echo ""
            done
        else
            # Show evenly spaced slices
            local step=$(( (nz - 1) / (NUM_SLICES - 1) ))
            step=$((step < 1 ? 1 : step))
            local shown=0
            for ((z=0; z<nz && shown<NUM_SLICES; z+=step)); do
                display_slice "$z" "$inj" "$dims" "$max_val"
                echo ""
                shown=$((shown + 1))
            done
        fi
        
        # Legend
        echo -e "${DIM}────────────────────────────────────────────────────────────────${RESET}"
        echo -e "Color Legend: ${C_ZERO}·zero${RESET} ${C_LOW}▪low${RESET} ${C_MEDLOW}▪med-low${RESET} ${C_MED}▪medium${RESET} ${C_MEDHIGH}▪med-high${RESET} ${C_HIGH}▪high${RESET}"
        echo -e "${DIM}Press Ctrl+C to exit${RESET}"
        
        # Sleep until next refresh
        sleep "$REFRESH_INTERVAL"
    done
}

# Handle arguments
show_help() {
    cat << HELP
TENSOR WATCH - Real-time Synthetic Sensory Monitor

Usage: $0 [OPTIONS]

Options:
    --sub-addr ADDR      ZMQ SUB address (default: tcp://127.0.0.1:5556)
    --refresh N          Refresh interval in seconds (default: 2)
    --slices N           Number of z-slices to display (default: 3)
    -h, --help           Show this help

Environment Variables:
    SUB_ADDR             ZMQ SUB address
    REFRESH_INTERVAL     Refresh interval
    NUM_SLICES           Number of slices

Examples:
    $0                               # Default settings
    $0 --slices 5 --refresh 1        # 5 slices, 1-second refresh
    SUB_ADDR=tcp://192.168.1.10:5556 $0

HELP
    exit 0
}

# Parse args
while [[ $# -gt 0 ]]; do
    case $1 in
        --sub-addr)
            SUB_ADDR="$2"
            shift 2
            ;;
        --refresh)
            REFRESH_INTERVAL="$2"
            shift 2
            ;;
        --slices)
            NUM_SLICES="$2"
            shift 2
            ;;
        -h|--help)
            show_help
            ;;
        *)
            echo "Unknown option: $1" >&2
            echo "Use -h for help" >&2
            exit 1
            ;;
    esac
done

# Trap for clean exit
trap 'echo -e "\n${C_HIGHLIGHT}Exiting...${RESET}"; exit 0' INT TERM

# Run
main
