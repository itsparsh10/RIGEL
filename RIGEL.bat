@echo off
title RIGEL — MK-I
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -Command "$c = Get-Content '%~f0'; $s = [System.String]::Join([char]10, $c[5..($c.Length-1)]); Invoke-Expression $s"
exit /b %ERRORLEVEL%

# ─── ANSI Color Constants ──────────────────────────────────────────────────
$esc = [char]27
$BOLD = "$esc[1m"
$DIM = "$esc[2m"
$UNDERLINE = "$esc[4m"
$RESET = "$esc[0m"

# Foreground colors
$BLACK = "$esc[30m"
$RED = "$esc[31m"
$GREEN = "$esc[32m"
$YELLOW = "$esc[33m"
$BLUE = "$esc[34m"
$MAGENTA = "$esc[35m"
$CYAN = "$esc[36m"
$WHITE = "$esc[37m"
$ORANGE = "$esc[38;5;208m"
$BRIGHT_BLACK = "$esc[90m"

# ─── Helpers ────────────────────────────────────────────────────────────────
$PROJECT_DIR = (Get-Location).Path
$LOG_FILE = "$PROJECT_DIR\logs\backend_startup.log"

# Clear the screen
Clear-Host

# Print splash screen
function Print-Splash {
    Write-Host ""
    Write-Host "                 ${BOLD}${WHITE}██████${ORANGE}╗ ${WHITE}██${ORANGE}╗  ${WHITE}██████${ORANGE}╗ ${WHITE}███████${ORANGE}╗${WHITE}██${ORANGE}╗     ${RESET}"
    Write-Host "                 ${BOLD}${WHITE}██${ORANGE}╔══${WHITE}██${ORANGE}╗${WHITE}██${ORANGE}║ ${WHITE}██${ORANGE}╔════╝ ${WHITE}██${ORANGE}╔════╝${WHITE}██${ORANGE}║     ${RESET}"
    Write-Host "                 ${BOLD}${WHITE}██████${ORANGE}╔╝${WHITE}██${ORANGE}║ ${WHITE}██${ORANGE}║  ${WHITE}███${ORANGE}╗${WHITE}█████${ORANGE}╗  ${WHITE}██${ORANGE}║     ${RESET}"
    Write-Host "                 ${BOLD}${WHITE}██${ORANGE}╔══${WHITE}██${ORANGE}╗${WHITE}██${ORANGE}║ ${WHITE}██${ORANGE}║   ${WHITE}██${ORANGE}║${WHITE}██${ORANGE}╔══╝  ${WHITE}██${ORANGE}║     ${RESET}"
    Write-Host "                 ${BOLD}${WHITE}██${ORANGE}║  ${WHITE}██${ORANGE}║${WHITE}██${ORANGE}║ ${ORANGE}╚${WHITE}██████${ORANGE}╔╝${WHITE}███████${ORANGE}╗${WHITE}███████${ORANGE}╗${RESET}"
    Write-Host "                 ${BOLD}${ORANGE}╚═╝  ╚═╝╚═╝  ╚═════╝ ╚══════╝╚══════╝${RESET}"
    Write-Host ""
    Write-Host "                               ${DIM}${WHITE}v0.2.0 — MK-I${RESET}"
    Write-Host ""
}

# Print a step with status indicator
function Print-Step($message, $status) {
    switch ($status) {
        "running" { Write-Host "  ${CYAN}⟳${RESET}  ${DIM}${message}${RESET}" }
        "done"    { Write-Host "  ${GREEN}✓${RESET}  ${message}" }
        "error"   { Write-Host "  ${RED}✗${RESET}  ${BOLD}${message}${RESET}" }
        "warn"    { Write-Host "  ${YELLOW}⚠${RESET}  ${message}" }
        "info"    { Write-Host "  ${BLUE}ℹ${RESET}  ${DIM}${message}${RESET}" }
        default   { Write-Host "  ${DIM}·${RESET}  ${DIM}${message}${RESET}" }
    }
}

# Print a section header
function Print-Header($msg) {
    Write-Host ""
    Write-Host "  ${BOLD}${WHITE}── ${msg} ──${RESET}"
    Write-Host ""
}

# Kill processes listening on specified ports
function Kill-StalePortListeners($port) {
    try {
        $connections = Get-NetTCPConnection -LocalPort $port -ErrorAction SilentlyContinue
        foreach ($conn in $connections) {
            $pid = $conn.OwningProcess
            if ($pid -and $pid -ne $PID) {
                Print-Step "Killing stale process $pid on port $port..." "warn"
                Stop-Process -Id $pid -Force -ErrorAction SilentlyContinue
            }
        }
    } catch {}
}

# Draw Dashboard Layout
function Draw-Dashboard {
    Clear-Host
    Write-Host ""
    Write-Host "                 ${BOLD}${WHITE}██████${ORANGE}╗ ${WHITE}██${ORANGE}╗  ${WHITE}██████${ORANGE}╗ ${WHITE}███████${ORANGE}╗${WHITE}██${ORANGE}╗     ${RESET}"
    Write-Host "                 ${BOLD}${WHITE}██${ORANGE}╔══${WHITE}██${ORANGE}╗${WHITE}██${ORANGE}║ ${WHITE}██${ORANGE}╔════╝ ${WHITE}██${ORANGE}╔════╝${WHITE}██${ORANGE}║     ${RESET}"
    Write-Host "                 ${BOLD}${WHITE}██████${ORANGE}╔╝${WHITE}██${ORANGE}║ ${WHITE}██${ORANGE}║  ${WHITE}███${ORANGE}╗${WHITE}█████${ORANGE}╗  ${WHITE}██${ORANGE}║     ${RESET}"
    Write-Host "                 ${BOLD}${WHITE}██${ORANGE}╔══${WHITE}██${ORANGE}╗${WHITE}██${ORANGE}║ ${WHITE}██${ORANGE}║   ${WHITE}██${ORANGE}║${WHITE}██${ORANGE}╔══╝  ${WHITE}██${ORANGE}║     ${RESET}"
    Write-Host "                 ${BOLD}${WHITE}██${ORANGE}║  ${WHITE}██${ORANGE}║${WHITE}██${ORANGE}║ ${ORANGE}╚${WHITE}██████${ORANGE}╔╝${WHITE}███████${ORANGE}╗${WHITE}███████${ORANGE}╗${RESET}"
    Write-Host "                 ${BOLD}${ORANGE}╚═╝  ╚═╝╚═╝  ╚═════╝ ╚══════╝╚══════╝${RESET}"
    Write-Host ""
    Write-Host "                       ${DIM}${WHITE}v0.2.0 — MK-I — Live Status${RESET}"
    Write-Host ""
    Write-Host "   ${BOLD}${WHITE}SYSTEM STATUS${RESET}"
    Write-Host "   ${BRIGHT_BLACK}─────────────────────────────────────────────────────────────────${RESET}"
    Write-Host "   ${ORANGE}◆${RESET} ${BOLD}Core Monolith:${RESET}   ${GREEN}Active${RESET} ${DIM}(PID: $BACKEND_PID)${RESET}"
    Write-Host "   ${ORANGE}◆${RESET} ${BOLD}Control Panel:${RESET}   ${UNDERLINE}${CYAN}${RIGEL_URL}${RESET}"
    Write-Host "   ${ORANGE}◆${RESET} ${BOLD}Active Model :${RESET}   ${BOLD}${WHITE}$MODEL_NAME${RESET}"
    Write-Host "   ${BRIGHT_BLACK}─────────────────────────────────────────────────────────────────${RESET}"
    Write-Host ""
    Write-Host "   ${BOLD}${WHITE}QUICK ACTIONS${RESET}"
    Write-Host "   ${BRIGHT_BLACK}─────────────────────────────────────────────────────────────────${RESET}"
    Write-Host "   ${DIM}▸${RESET} Press ${BOLD}${CYAN}[o]${RESET} to launch interface in your browser"
    Write-Host "   ${DIM}▸${RESET} Press ${BOLD}${RED}[q]${RESET} to gracefully terminate all services"
    Write-Host "   ${BRIGHT_BLACK}─────────────────────────────────────────────────────────────────${RESET}"
    Write-Host ""
    Write-Host "   ${BOLD}${WHITE}LIVE ACTIVITY LOGS (LAST 5 LINES)${RESET}"
    Write-Host "   ${BRIGHT_BLACK}─────────────────────────────────────────────────────────────────${RESET}"
    
    if (Test-Path $LOG_FILE) {
        $lines = Get-Content $LOG_FILE -Tail 5
        foreach ($line in $lines) {
            $clean = $line.Trim()
            if ($clean) {
                Write-Host "    ${DIM}$clean${RESET}"
            }
        }
    }
    Write-Host ""
}

# Watchdog and user state
$global:userQuit = $false
$restartCount = 0
$maxRestarts = 3

function Start-BackendProcess {
    $env:RUST_LOG = "info"
    $global:backendProcess = Start-Process -FilePath $BIN -ArgumentList "--no-browser" -NoNewWindow -PassThru -RedirectStandardOutput $LOG_FILE -RedirectStandardError $LOG_FILE
    $global:BACKEND_PID = $backendProcess.Id
}

# ─── Main Flow ─────────────────────────────────────────────────────────────

try {
    # Check if running off an external volume (USB/External Drive) on Windows
    try {
        $driveLetter = (Get-Item $PROJECT_DIR).Root.Name
        $drive = New-Object System.IO.DriveInfo($driveLetter)
        if ($drive.DriveType -eq 'Removable') {
            Write-Host "  ${ORANGE}╔═══════════════════════════════════════════════════════════════════════╗${RESET}"
            Write-Host "  ${ORANGE}║${RESET}  ${BOLD}${YELLOW}WARNING: Running from USB Drive / External Volume${RESET}                  ${ORANGE}║${RESET}"
            Write-Host "  ${ORANGE}║${RESET}  FAT32/exFAT filesystems do not support Unix execution permissions.  ${ORANGE}║${RESET}"
            Write-Host "  ${ORANGE}║${RESET}  For best performance and to avoid permission errors:                ${ORANGE}║${RESET}"
            Write-Host "  ${ORANGE}║${RESET}  Copy the ${BOLD}RIGEL — MK-I${RESET} folder to your ${BOLD}Desktop${RESET} or ${BOLD}Documents${RESET}.           ${ORANGE}║${RESET}"
            Write-Host "  ${ORANGE}╚═══════════════════════════════════════════════════════════════════════╝${RESET}"
            Write-Host ""
            Read-Host "  Press [Enter] to continue anyway, or [Ctrl+C] to cancel..."
            Write-Host ""
        }
    } catch {}

    Print-Splash
    Write-Host "  ${BOLD}${GREEN}Starting RIGEL — MK-I Launcher...${RESET}"
    Write-Host ""

    Print-Header "System Initialization"

    # 1. Folder Verification
    $requiredDirs = @("logs", "cache", "memory", "models", "uploads", "data", "vision_cache", "config")
    foreach ($dir in $requiredDirs) {
        $dirPath = "$PROJECT_DIR\$dir"
        if (-not (Test-Path $dirPath)) {
            New-Item -Path $dirPath -ItemType Directory -Force | Out-Null
            Print-Step "Created required directory: $dir" "info"
        }
    }
    Print-Step "Directory structure verified." "done"

    # 2. Runtime Verification
    $BIN = "$PROJECT_DIR\runtime\bin\rigel-launcher.exe"
    if (-not (Test-Path $BIN)) {
        Write-Host ""
        Print-Step "Runtime executable missing ($BIN)!" "error"
        Write-Host "  ${DIM}Please ensure you extracted the release ZIP completely.${RESET}"
        Read-Host "  Press Enter to exit..."
        exit 1
    }

    if (-not (Test-Path "$PROJECT_DIR\runtime\bin\llama-server.exe") -and -not (Test-Path "$PROJECT_DIR\runtime\bin\llama-server")) {
        Write-Host ""
        Print-Step "LLM server executable missing (runtimein\llama-server)!" "error"
        Write-Host "  ${DIM}Please ensure you extracted the release ZIP completely.${RESET}"
        Read-Host "  Press Enter to exit..."
        exit 1
    }
    Print-Step "Runtime executables verified." "done"

    # 3. Frontend Static Assets Verification
    $frontendDist = "$PROJECT_DIR\frontend\dist\index.html"
    if (-not (Test-Path $frontendDist)) {
        Write-Host ""
        Print-Step "Frontend static assets missing (frontend\dist\index.html)!" "error"
        Write-Host "  ${DIM}The release ZIP may be corrupted or incomplete.${RESET}"
        Read-Host "  Press Enter to exit..."
        exit 1
    }
    Print-Step "Frontend static assets verified." "done"

    # 4. Configuration Verification
    $configFile = "$PROJECT_DIR\config\settings.toml"
    if (-not (Test-Path $configFile)) {
        Write-Host ""
        Print-Step "Configuration file missing (config\settings.toml)!" "error"
        Write-Host "  ${DIM}The release ZIP may be corrupted or incomplete.${RESET}"
        Read-Host "  Press Enter to exit..."
        exit 1
    }
    Print-Step "Configuration file verified." "done"

    Print-Header "Initializing AI Services"

    # Port cleanups
    Kill-StalePortListeners 8080
    Kill-StalePortListeners 8081

    Print-Step "Spawning backend process..." "running"
    
    # Initialize startup log
    New-Item -Path $LOG_FILE -ItemType File -Force | Out-Null

    Start-BackendProcess

    # Loading Animation for LLM Model
    $spinner_idx = 0
    $start_time = [DateTime]::Now
    $timeout = 300 # 5 minutes timeout for slow USB loads
    $RIGEL_URL = ""
    $MODEL_STATUS = "pending"
    $MODEL_NAME = "Default Model"

    while ($true) {
        # Check if backend died
        if ($backendProcess.HasExited) {
            Write-Host ""
            Print-Step "Backend failed to start or crashed!" "error"
            Write-Host "  Backend Logs:"
            if (Test-Path $LOG_FILE) {
                Get-Content $LOG_FILE | Select-Object -Last 20
            }
            exit 1
        }

        # Check timeout
        $elapsed = ([DateTime]::Now - $start_time).TotalSeconds
        if ($elapsed -gt $timeout) {
            Write-Host ""
            Print-Step "Timed out waiting for model to load!" "error"
            exit 1
        }

        # Wait until the web server actually binds and logs "Server ready at"
        if (Test-Path $LOG_FILE) {
            $log_content = Get-Content $LOG_FILE -Raw
            if ($log_content -match "Server ready at http://127.0.0.1:\d+") {
                if ($log_content -match "http://127.0.0.1:\d+") {
                    $RIGEL_URL = $Matches[0]
                }
                
                $log_lines = Get-Content $LOG_FILE
                $success_line = $log_lines | Where-Object { $_ -like "*Successfully auto-loaded model:*" }
                if ($success_line) {
                    $MODEL_STATUS = "loaded"
                    $MODEL_NAME = $success_line -replace ".*Successfully auto-loaded model: ", ""
                } elseif ($log_lines | Where-Object { $_ -like "*Failed to auto-load model*" }) {
                    $MODEL_STATUS = "failed"
                } else {
                    $MODEL_STATUS = "none"
                }
                break
            }
        }

        # Render glowing scanner bar
        $track_len = 20
        $pos = $spinner_idx % $track_len
        $dir = [math]::Floor($spinner_idx / $track_len) % 2
        if ($dir -eq 1) {
            $pos = $track_len - 1 - $pos
        }
        
        $bar = ""
        for ($i = 0; $i -lt $track_len; $i++) {
            if ($i -eq $pos) {
                $bar += "${ORANGE}█${RESET}"
            } elseif (($i -eq ($pos - 1)) -or ($i -eq ($pos + 1))) {
                $bar += "${ORANGE}▒${RESET}"
            } else {
                $bar += "${BRIGHT_BLACK}░${RESET}"
            }
        }
        
        $spinner_idx++
        $elapsed_rounded = [math]::Round($elapsed)
        
        if ($RIGEL_URL) {
            Write-Host -NoNewline "`r  ${CYAN}●${RESET}  [${bar}]  ${DIM}Server up at $RIGEL_URL. Loading LLM model... ($elapsed_rounded s)${RESET}"
        } else {
            Write-Host -NoNewline "`r  ${CYAN}●${RESET}  [${bar}]  ${DIM}Booting Axum server... ($elapsed_rounded s)${RESET}"
        }
        
        Start-Sleep -Milliseconds 100
    }

    # Clear loading line
    Write-Host -NoNewline "`r${esc}[K"

    if ($MODEL_STATUS -eq "loaded") {
        Print-Step "Backend server running at $RIGEL_URL" "done"
        Print-Step "AI Engine ready (Loaded: $MODEL_NAME)" "done"
    } elseif ($MODEL_STATUS -eq "failed") {
        Print-Step "Backend server running at $RIGEL_URL" "done"
        Print-Step "Model auto-load failed. (You can load one manually in the Web UI)" "warn"
    } else {
        Print-Step "Backend server running at $RIGEL_URL" "done"
        Print-Step "No models found in models/ directory. (Download one via Web UI)" "warn"
    }

    Print-Header "Launching Application"

    if (-not $RIGEL_URL) {
        $RIGEL_URL = "http://127.0.0.1:8080"
    }

    Print-Step "Opening $RIGEL_URL in your browser..." "running"
    Start-Sleep -Milliseconds 500
    Start-Process $RIGEL_URL
    Print-Step "Redirected successfully." "done"

    # Start Dashboard loop
    Draw-Dashboard

    $quit = $false
    while (-not $quit) {
        # Read user keypress with 1s timeout
        for ($k = 0; $k -lt 10; $k++) {
            if ([Console]::KeyAvailable) {
                $keyInfo = [Console]::ReadKey($true)
                $key = $keyInfo.KeyChar
                switch ($key) {
                    'q' { $quit = $true; $global:userQuit = $true; break }
                    'Q' { $quit = $true; $global:userQuit = $true; break }
                    'o' {
                        Write-Host "`n  ${CYAN}Opening browser tab to $RIGEL_URL...${RESET}"
                        Start-Process $RIGEL_URL
                        Start-Sleep -Seconds 1
                        break
                    }
                    'O' {
                        Write-Host "`n  ${CYAN}Opening browser tab to $RIGEL_URL...${RESET}"
                        Start-Process $RIGEL_URL
                        Start-Sleep -Seconds 1
                        break
                    }
                }
            }
            Start-Sleep -Milliseconds 100
        }

        # Verify backend is still running
        if ($backendProcess.HasExited) {
            if ($global:userQuit) {
                break
            }
            $exitCode = $backendProcess.ExitCode
            Write-Host ""
            Print-Step "Backend monolith exited unexpectedly with code $exitCode!" "error"
            
            $crashLog = "$PROJECT_DIR\logs\crash.log"
            "==========================================" | Out-File $crashLog -Append
            "CRASH DETECTED AT: $(Get-Date)" | Out-File $crashLog -Append
            "Exit Code: $exitCode" | Out-File $crashLog -Append
            "Last 50 lines of startup log:" | Out-File $crashLog -Append
            if (Test-Path $LOG_FILE) {
                Get-Content $LOG_FILE -Tail 50 | Out-File $crashLog -Append
            }
            "==========================================" | Out-File $crashLog -Append
            
            if ($restartCount -lt $maxRestarts) {
                $restartCount++
                Print-Step "Watchdog: Auto-restarting backend ($restartCount/$maxRestarts)..." "warn"
                Start-BackendProcess
                Start-Sleep -Seconds 3
                Draw-Dashboard
            } else {
                Print-Step "Watchdog: Max restart attempts reached. Terminating launcher." "error"
                Write-Host -ForegroundColor Red "  Please check $crashLog for detailed logs."
                Read-Host "  Press Enter to exit..."
                break
            }
        }

        if (-not $quit) {
            # Redraw the dashboard
            Draw-Dashboard
        }
    }
}
finally {
    $global:userQuit = $true
    Write-Host ""
    Print-Step "Shutting down RIGEL — MK-I services..." "running"

    if ($global:backendProcess -and -not $global:backendProcess.HasExited) {
        Stop-Process -Id $global:BACKEND_PID -Force -ErrorAction SilentlyContinue
        Print-Step "Stopped backend monolith." "done"
    }

    # Clean up any residual llama-servers running locally
    Get-Process -Name "llama-server" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue

    # Remove temporary logs
    if (Test-Path $LOG_FILE) {
        Remove-Item -Path $LOG_FILE -ErrorAction SilentlyContinue
    }

    Print-Step "System cleanup finished." "done"
    Write-Host ""
}
