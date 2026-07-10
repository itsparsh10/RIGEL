#!/bin/bash

# ═══════════════════════════════════════════════════════════════════════
#  RIGEL — MK-I — Production Startup Script
#  Beautiful terminal UI with ANSI colors and progress tracking
# ═══════════════════════════════════════════════════════════════════════

# ─── ANSI Color Constants ──────────────────────────────────────────────────
BOLD=$'\033[1m'
DIM=$'\033[2m'
UNDERLINE=$'\033[4m'
BLINK=$'\033[5m'
RESET=$'\033[0m'

# Foreground colors
BLACK=$'\033[30m'
RED=$'\033[31m'
GREEN=$'\033[32m'
YELLOW=$'\033[33m'
BLUE=$'\033[34m'
MAGENTA=$'\033[35m'
CYAN=$'\033[36m'
WHITE=$'\033[37m'
ORANGE=$'\033[38;5;208m'
BRIGHT_BLACK=$'\033[90m'

# ─── Helpers ────────────────────────────────────────────────────────────────
PROJECT_DIR="$(cd "$(dirname "$0")" && pwd)"
LOG_FILE="$PROJECT_DIR/logs/backend_startup.log"

# Clear the screen
clear

print_splash() {
  cat << EOF

                 ${BOLD}${WHITE}██████${ORANGE}╗ ${WHITE}██${ORANGE}╗  ${WHITE}██████${ORANGE}╗ ${WHITE}███████${ORANGE}╗${WHITE}██${ORANGE}╗     ${RESET}
                 ${BOLD}${WHITE}██${ORANGE}╔══${WHITE}██${ORANGE}╗${WHITE}██${ORANGE}║ ${WHITE}██${ORANGE}╔════╝ ${WHITE}██${ORANGE}╔════╝${WHITE}██${ORANGE}║     ${RESET}
                 ${BOLD}${WHITE}██████${ORANGE}╔╝${WHITE}██${ORANGE}║ ${WHITE}██${ORANGE}║  ${WHITE}███${ORANGE}╗${WHITE}█████${ORANGE}╗  ${WHITE}██${ORANGE}║     ${RESET}
                 ${BOLD}${WHITE}██${ORANGE}╔══${WHITE}██${ORANGE}╗${WHITE}██${ORANGE}║ ${WHITE}██${ORANGE}║   ${WHITE}██${ORANGE}║${WHITE}██${ORANGE}╔══╝  ${WHITE}██${ORANGE}║     ${RESET}
                 ${BOLD}${WHITE}██${ORANGE}║  ${WHITE}██${ORANGE}║${WHITE}██${ORANGE}║ ${ORANGE}╚${WHITE}██████${ORANGE}╔╝${WHITE}███████${ORANGE}╗${WHITE}███████${ORANGE}╗${RESET}
                 ${BOLD}${ORANGE}╚═╝  ╚═╝╚═╝  ╚═════╝ ╚══════╝╚══════╝${RESET}

                              ${DIM}${WHITE}v0.2.0 — MK-I${RESET}

EOF
}

print_step() {
  local message="$1"
  local status="$2"
  case "$status" in
    "running") echo -e "  ${CYAN}⟳${RESET}  ${DIM}${message}${RESET}" ;;
    "done")    echo -e "  ${GREEN}✓${RESET}  ${message}" ;;
    "error")   echo -e "  ${RED}✗${RESET}  ${BOLD}${message}${RESET}" ;;
    "warn")    echo -e "  ${YELLOW}⚠${RESET}  ${message}" ;;
    "info")    echo -e "  ${BLUE}ℹ${RESET}  ${DIM}${message}${RESET}" ;;
    *)         echo -e "  ${DIM}·${RESET}  ${DIM}${message}${RESET}" ;;
  esac
}

print_header() {
  echo ""
  echo -e "  ${BOLD}${WHITE}── ${1} ──${RESET}"
  echo ""
}

USER_QUIT=false
RESTART_COUNT=0
MAX_RESTARTS=3

cleanup() {
  USER_QUIT=true
  local exit_code=$?
  echo ""
  print_step "Shutting down RIGEL — MK-I services..." "running"
  if [ -n "$BACKEND_PID" ]; then
    kill "$BACKEND_PID" 2>/dev/null
    wait "$BACKEND_PID" 2>/dev/null
    print_step "Stopped backend monolith." "done"
  fi
  pkill -f llama-server 2>/dev/null
  rm -f "$LOG_FILE"
  print_step "System cleanup finished." "done"
  echo ""
  if [ $exit_code -ne 0 ]; then
    echo -e "  ${RED}RIGEL — MK-I stopped with code $exit_code.${RESET}"
    read -p "  Press Enter to close..."
  fi
  exit $exit_code
}

trap cleanup EXIT INT TERM

cd "$PROJECT_DIR" || exit 1


print_splash
echo -e "  ${BOLD}${GREEN}Starting RIGEL — MK-I Launcher...${RESET}"
echo ""

print_header "System Initialization"

# 1. Folder Verification
for dir in logs cache memory models uploads data vision_cache config; do
    if [ ! -d "$PROJECT_DIR/$dir" ]; then
        mkdir -p "$PROJECT_DIR/$dir"
        print_step "Created required directory: $dir/" "info"
    fi
done
print_step "Directory structure verified." "done"

# 2. Runtime Verification
BIN="$PROJECT_DIR/runtime/bin/rigel-launcher"
if [ ! -f "$BIN" ]; then
  echo ""
  print_step "Runtime executable missing ($BIN)!" "error"
  echo -e "  ${DIM}Please ensure you extracted the release ZIP completely.${RESET}"
  read -p "  Press Enter to exit..."
  exit 1
fi

if [ ! -f "$PROJECT_DIR/runtime/bin/llama-server" ]; then
  echo ""
  print_step "LLM server executable missing (runtime/bin/llama-server)!" "error"
  echo -e "  ${DIM}Please ensure you extracted the release ZIP completely.${RESET}"
  read -p "  Press Enter to exit..."
  exit 1
fi

chmod +x "$BIN" 2>/dev/null
chmod +x "$PROJECT_DIR/runtime/bin/llama-server" 2>/dev/null || true
chmod +x "$PROJECT_DIR/runtime/bin/"*.dylib 2>/dev/null || true

# 3. Frontend Static Assets Verification
if [ ! -f "$PROJECT_DIR/frontend/dist/index.html" ]; then
  echo ""
  print_step "Frontend static assets missing (frontend/dist/index.html)!" "error"
  echo -e "  ${DIM}The release ZIP may be corrupted or incomplete.${RESET}"
  echo -e "  ${DIM}Please re-download and extract RIGEL-MK-I-(Lite|Full).zip.${RESET}"
  read -p "  Press Enter to exit..."
  exit 1
fi
print_step "Frontend static assets verified." "done"

# 4. Configuration Verification
if [ ! -f "$PROJECT_DIR/config/settings.toml" ]; then
  echo ""
  print_step "Configuration file missing (config/settings.toml)!" "error"
  echo -e "  ${DIM}The release ZIP may be corrupted or incomplete.${RESET}"
  read -p "  Press Enter to exit..."
  exit 1
fi
print_step "Configuration file verified." "done"

print_header "Initializing AI Services"

print_step "Spawning backend process..." "running"
> "$LOG_FILE"

start_backend() {
  export RUST_LOG=info
  "$BIN" --no-browser > "$LOG_FILE" 2>&1 &
  BACKEND_PID=$!
}

start_backend

spinner=( '⠋' '⠙' '⠹' '⠸' '⠼' '⠴' '⠦' '⠧' '⠇' '⠏' )
spinner_idx=0
start_time=$(date +%s)
timeout=300
RIGEL_URL=""
MODEL_STATUS="pending"
MODEL_NAME="Default Model"

while true; do
  if ! kill -0 "$BACKEND_PID" 2>/dev/null; then
    echo ""
    print_step "Backend failed to start or crashed!" "error"
    echo -e "  ${DIM}Backend Logs:${RESET}"
    cat "$LOG_FILE"
    exit 1
  fi

  current_time=$(date +%s)
  elapsed=$((current_time - start_time))
  if [ $elapsed -gt $timeout ]; then
    echo ""
    print_step "Timed out waiting for server to start!" "error"
    exit 1
  fi

  if grep -q "Server ready at" "$LOG_FILE"; then
    RIGEL_URL=$(grep -oE "http://127.0.0.1:[0-9]+" "$LOG_FILE" | head -n 1)
    
    if grep -q "Successfully auto-loaded model:" "$LOG_FILE"; then
      MODEL_STATUS="loaded"
      MODEL_NAME=$(grep -oE "Successfully auto-loaded model: .*" "$LOG_FILE" | head -n 1 | sed 's/Successfully auto-loaded model: //')
    elif grep -q "Failed to auto-load model" "$LOG_FILE"; then
      MODEL_STATUS="failed"
    else
      MODEL_STATUS="none"
    fi
    break
  fi

  track_len=20
  pos=$(( spinner_idx % track_len ))
  dir=$(( (spinner_idx / track_len) % 2 ))
  if [ $dir -eq 1 ]; then
    pos=$(( track_len - 1 - pos ))
  fi
  
  bar=""
  for ((i=0; i<track_len; i++)); do
    if [ $i -eq $pos ]; then
      bar="${bar}${ORANGE}█${RESET}"
    elif [ $i -eq $((pos - 1)) ] || [ $i -eq $((pos + 1)) ]; then
      bar="${bar}${ORANGE}▒${RESET}"
    else
      bar="${bar}${BRIGHT_BLACK}░${RESET}"
    fi
  done
  
  spinner_idx=$(( spinner_idx + 1 ))
  
  if [ -n "$RIGEL_URL" ]; then
    echo -ne "\r  ${CYAN}●${RESET}  [${bar}]  ${DIM}Server up at $RIGEL_URL. Loading LLM model... ($elapsed s)${RESET}"
  else
    echo -ne "\r  ${CYAN}●${RESET}  [${bar}]  ${DIM}Booting Axum server... ($elapsed s)${RESET}"
  fi
  
  sleep 0.1
done

echo -ne "\r\033[K"

if [ "$MODEL_STATUS" = "loaded" ]; then
  print_step "Backend server running at $RIGEL_URL" "done"
  print_step "AI Engine ready (Loaded: $MODEL_NAME)" "done"
elif [ "$MODEL_STATUS" = "failed" ]; then
  print_step "Backend server running at $RIGEL_URL" "done"
  print_step "Model auto-load failed. (You can load one manually in the Web UI)" "warn"
else
  print_step "Backend server running at $RIGEL_URL" "done"
  print_step "No models found in models/ directory. (Download one via Web UI)" "warn"
fi

draw_dashboard() {
  clear
  cat << EOF

                 ${BOLD}${WHITE}██████${ORANGE}╗ ${WHITE}██${ORANGE}╗  ${WHITE}██████${ORANGE}╗ ${WHITE}███████${ORANGE}╗${WHITE}██${ORANGE}╗     ${RESET}
                 ${BOLD}${WHITE}██${ORANGE}╔══${WHITE}██${ORANGE}╗${WHITE}██${ORANGE}║ ${WHITE}██${ORANGE}╔════╝ ${WHITE}██${ORANGE}╔════╝${WHITE}██${ORANGE}║     ${RESET}
                 ${BOLD}${WHITE}██████${ORANGE}╔╝${WHITE}██${ORANGE}║ ${WHITE}██${ORANGE}║  ${WHITE}███${ORANGE}╗${WHITE}█████${ORANGE}╗  ${WHITE}██${ORANGE}║     ${RESET}
                 ${BOLD}${WHITE}██${ORANGE}╔══${WHITE}██${ORANGE}╗${WHITE}██${ORANGE}║ ${WHITE}██${ORANGE}║   ${WHITE}██${ORANGE}║${WHITE}██${ORANGE}╔══╝  ${WHITE}██${ORANGE}║     ${RESET}
                 ${BOLD}${WHITE}██${ORANGE}║  ${WHITE}██${ORANGE}║${WHITE}██${ORANGE}║ ${ORANGE}╚${WHITE}██████${ORANGE}╔╝${WHITE}███████${ORANGE}╗${WHITE}███████${ORANGE}╗${RESET}
                 ${BOLD}${ORANGE}╚═╝  ╚═╝╚═╝  ╚═════╝ ╚══════╝╚══════╝${RESET}

                       ${DIM}${WHITE}v0.2.0 — MK-I — Live Status${RESET}

   ${BOLD}${WHITE}SYSTEM STATUS${RESET}
   ${BRIGHT_BLACK}─────────────────────────────────────────────────────────────────${RESET}
   ${ORANGE}◆${RESET} ${BOLD}Core Monolith:${RESET}   ${GREEN}Active${RESET} ${DIM}(PID: $BACKEND_PID)${RESET}
   ${ORANGE}◆${RESET} ${BOLD}Control Panel:${RESET}   ${UNDERLINE}${CYAN}${RIGEL_URL}${RESET}
   ${ORANGE}◆${RESET} ${BOLD}Active Model :${RESET}   ${BOLD}${WHITE}$MODEL_NAME${RESET}
   ${BRIGHT_BLACK}─────────────────────────────────────────────────────────────────${RESET}

   ${BOLD}${WHITE}QUICK ACTIONS${RESET}
   ${BRIGHT_BLACK}─────────────────────────────────────────────────────────────────${RESET}
   ${DIM}▸${RESET} Press ${BOLD}${CYAN}[o]${RESET} to launch interface in your browser
   ${DIM}▸${RESET} Press ${BOLD}${RED}[q]${RESET} to gracefully terminate all services
   ${BRIGHT_BLACK}─────────────────────────────────────────────────────────────────${RESET}

   ${BOLD}${WHITE}LIVE ACTIVITY LOGS (LAST 5 LINES)${RESET}
   ${BRIGHT_BLACK}─────────────────────────────────────────────────────────────────${RESET}
EOF
  tail -n 5 "$LOG_FILE" | while read -r logline; do
    clean_line=$(echo "$logline" | tr -d '\r')
    if [ -n "$clean_line" ]; then
      echo -e "   ${DIM} $clean_line${RESET}"
    fi
  done
  echo ""
}

print_header "Launching Application"

if [ -z "$RIGEL_URL" ]; then
  RIGEL_URL="http://127.0.0.1:8080"
fi

# Verify the backend health endpoint actually responds
print_step "Verifying backend health endpoint..." "running"
for try in 1 2 3; do
  if curl -sf "${RIGEL_URL}/health" > /dev/null 2>&1; then
    print_step "Backend health confirmed." "done"
    break
  fi
  sleep 1
done

print_step "Opening $RIGEL_URL in your browser..." "running"
sleep 0.5
open "$RIGEL_URL"
print_step "Redirected successfully." "done"

draw_dashboard

while true; do
  if read -t 1 -n 1 -s key; then
    case "$key" in
      q|Q)
        echo -e "\n  ${RED}Shutting down Services...${RESET}"
        USER_QUIT=true
        break
        ;;
      o|O)
        echo -e "\n  ${CYAN}Opening browser tab to $RIGEL_URL...${RESET}"
        open "$RIGEL_URL"
        sleep 1
        draw_dashboard
        ;;
    esac
  fi

  if ! kill -0 "$BACKEND_PID" 2>/dev/null; then
    if [ "$USER_QUIT" = "true" ]; then
      break
    fi
    wait "$BACKEND_PID" 2>/dev/null
    exit_code=$?
    
    echo ""
    print_step "Backend monolith exited unexpectedly with code $exit_code!" "error"
    
    CRASH_LOG="$PROJECT_DIR/logs/crash.log"
    echo "==========================================" >> "$CRASH_LOG"
    echo "CRASH DETECTED AT: $(date)" >> "$CRASH_LOG"
    echo "Exit Code: $exit_code" >> "$CRASH_LOG"
    echo "Last 50 lines of startup log:" >> "$CRASH_LOG"
    tail -n 50 "$LOG_FILE" >> "$CRASH_LOG"
    echo "==========================================" >> "$CRASH_LOG"
    
    if [ $RESTART_COUNT -lt $MAX_RESTARTS ]; then
      RESTART_COUNT=$((RESTART_COUNT + 1))
      print_step "Watchdog: Auto-restarting backend ($RESTART_COUNT/$MAX_RESTARTS)..." "warn"
      start_backend
      sleep 3
      draw_dashboard
    else
      print_step "Watchdog: Max restart attempts reached. Terminating launcher." "error"
      echo -e "  ${RED}Please check $CRASH_LOG for detailed logs.${RESET}"
      read -p "  Press Enter to exit..."
      break
    fi
  fi

  draw_dashboard
done
