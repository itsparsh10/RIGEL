#!/usr/bin/env python3
"""
RIGEL — MK-I Packager
==============
A lightweight, cross-platform packaging script that:
1. Compiles the backend launcher to release mode.
2. Builds the frontend if not already compiled.
3. Stages runtime binaries (llama-server, libraries, and rigel-launcher).
4. Packages everything into a slim, portable ZIP distribution, excluding gigabytes of build caches.
"""

import os
import sys
import shutil
import zipfile
import subprocess
import argparse
import time
from pathlib import Path

# Paths relative to the project root
ROOT = Path(__file__).resolve().parent.parent
LITE_ZIP_NAME = "RIGEL-MK-I-Lite.zip"
FULL_ZIP_NAME = "RIGEL-MK-I-Full.zip"

EXCLUDE_DIRS = {
    ".git",
    ".github",
    ".vscode",
    "target",
    "node_modules",
    ".fastembed_cache",
    "cache",
    "vision_cache",
    "logs",
    "uploads",
    "data",         # Exclude user databases completely for privacy
    ".cache",       # Exclude HF/user cache directories
    "__pycache__",  # Exclude Python compiled caches
}

EXCLUDE_FILES = {
    ".DS_Store",
    "Thumbs.db",
    "Cargo.lock.expected",
    "mark2-launcher",     # Exclude legacy launcher duplicate
    "benchmark.json"      # Exclude benchmark results
}

def print_step(msg, status="info"):
    colors = {
        "info": "\033[94m⟳\033[0m",
        "done": "\033[92m✓\033[0m",
        "warn": "\033[93m⚠\033[0m",
        "error": "\033[91m✗\033[0m"
    }
    prefix = colors.get(status, "·")
    print(f"  {prefix}  {msg}")

def run_command(cmd, cwd=None, error_msg="Command failed"):
    try:
        result = subprocess.run(cmd, shell=True, cwd=cwd, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        return True
    except subprocess.CalledProcessError as e:
        print_step(f"{error_msg}: {e.stderr.decode().strip()}", "error")
        return False

def check_requirements():
    print_step("Checking environment requirements...")
    # Check node/npm
    if not shutil.which("node") or not shutil.which("npm"):
        print_step("Node.js / npm not found! Make sure they are installed for compiling the frontend.", "warn")
    # Check rust
    if not shutil.which("cargo"):
        print_step("Rust / Cargo not found! Make sure they are installed for compiling the backend launcher.", "warn")

def build_backend():
    print_step("Compiling backend launcher in Release mode...")
    cmd = "cargo build -p rigel-launcher --release"
    if run_command(cmd, ROOT, "Failed to compile backend launcher"):
        print_step("Backend launcher compiled successfully.", "done")
        return True
    return False

def build_frontend(force=False):
    frontend_dir = ROOT / "frontend"
    dist_html = frontend_dir / "dist" / "index.html"
    
    if dist_html.exists() and not force:
        print_step("Frontend already built (found dist/index.html). Skipping compilation.", "done")
        print_step("To rebuild, run with --force-frontend or delete frontend/dist/", "info")
        return True

    if force:
        print_step("Force flag passed. Cleaning old frontend distribution...", "info")
        dist_dir = frontend_dir / "dist"
        if dist_dir.exists():
            shutil.rmtree(dist_dir)

    print_step("Frontend build not found or rebuild forced. Building now...")
    # npm install
    node_modules = frontend_dir / "node_modules"
    if not node_modules.exists():
        print_step("node_modules not found. Running npm install (this may take a minute)...")
        if not run_command("npm install", frontend_dir, "npm install failed"):
            return False
            
    # npm run build
    print_step("Running npm run build...")
    if run_command("npm run build", frontend_dir, "Vite compilation failed"):
        print_step("Frontend compiled to dist/ successfully.", "done")
        return True
    return False

def stage_binaries():
    print_step("Staging binaries to runtime/bin/ ...")
    runtime_bin = ROOT / "runtime" / "bin"
    runtime_bin.mkdir(parents=True, exist_ok=True)
    
    # 1. Copy rigel-launcher executable
    binary_name = "rigel-launcher.exe" if os.name == 'nt' else "rigel-launcher"
    release_binary = ROOT / "target" / "release" / binary_name
    
    if release_binary.exists():
        shutil.copy2(release_binary, runtime_bin / binary_name)
        print_step(f"Staged backend launcher to {runtime_bin / binary_name}", "done")
    else:
        print_step(f"Release binary not found at {release_binary}! Run cargo build first.", "warn")

    # 2. Run stage_runtime.sh if on Unix to copy llama-server
    stage_sh = ROOT / "scripts" / "stage_runtime.sh"
    if stage_sh.exists() and os.name != 'nt':
        print_step("Running stage_runtime.sh to stage llama-server...")
        run_command(f'bash "{stage_sh}"', ROOT, "Failed staging llama runtime")
    else:
        print_step("Ensure llama-server and required libraries are placed in runtime/bin/", "warn")

def get_dir_size(path):
    total = 0
    try:
        for entry in os.scandir(path):
            if entry.is_file():
                total += entry.stat().st_size
            elif entry.is_dir():
                total += get_dir_size(entry.path)
    except Exception:
        pass
    return total

def format_size(size_bytes):
    for unit in ['B', 'KB', 'MB', 'GB']:
        if size_bytes < 1024.0:
            return f"{size_bytes:.2f} {unit}"
        size_bytes /= 1024.0
    return f"{size_bytes:.2f} TB"

def zip_project(zip_path, exclude_models=False):
    print_step(f"Creating ZIP archive at {zip_path} ...")
    
    files_count = 0
    total_uncompressed_size = 0

    with zipfile.ZipFile(zip_path, 'w', zipfile.ZIP_DEFLATED) as zipf:
        # Add models directory entry with proper Unix directory permissions (0o040000 | 0o755)
        zinfo = zipfile.ZipInfo(os.path.join("RIGEL-MK-I", "models" + "/"))
        zinfo.external_attr = (16384 | 0o755) << 16
        zipf.writestr(zinfo, "")
        
        for root, dirs, files in os.walk(ROOT):
            # Resolve directory paths relative to root
            rel_root = os.path.relpath(root, ROOT)
            
            # Skip excluded top-level directories or specific folders
            path_parts = rel_root.split(os.sep)
            
            # Skip directories matching EXCLUDE_DIRS (only match full path parts, not prefixes)
            # Special case: 'dist' is skipped only at root level (not frontend/dist/)
            if any(part in EXCLUDE_DIRS for part in path_parts if part != '.'):
                continue
            # Skip only the root-level dist/ output directory, preserve frontend/dist/
            if path_parts == ['dist']:
                continue
                
            # Skip llama.cpp source directory, keeping only runtime/bin
            if "runtime" in path_parts:
                idx = path_parts.index("runtime")
                if len(path_parts) > idx + 1 and path_parts[idx + 1] == "llama.cpp":
                    # Exclude the llama.cpp compilation folder
                    continue

            # Skip models files completely if requested
            if exclude_models and "models" in path_parts:
                continue

            for file in files:
                # Exclude databases, logs, tsbuildinfo, and duplicate launcher binary
                if (file.endswith('.zip') or 
                    file in EXCLUDE_FILES or 
                    file.endswith('.log') or 
                    file.endswith('.db') or 
                    file.endswith('.db-journal') or 
                    file.endswith('.db-wal') or 
                    file.endswith('.db-shm') or 
                    file.endswith('.tsbuildinfo')):
                    continue
                
                # Option A model selection: only allow SmolLM2-360M-Instruct-Q4_K_M.gguf
                if "models" in path_parts:
                    if file.endswith('.gguf') and file != "SmolLM2-360M-Instruct-Q4_K_M.gguf":
                        continue
                    
                file_path = Path(root) / file
                rel_file_path = os.path.relpath(file_path, ROOT)
                
                # Check file size and add to zip
                try:
                    size = file_path.stat().st_size
                    total_uncompressed_size += size
                    
                    # Create ZipInfo to preserve permissions, prefixing with RIGEL-MK-I directory
                    zip_entry_path = os.path.join("RIGEL-MK-I", rel_file_path)
                    zinfo = zipfile.ZipInfo(zip_entry_path)
                    # Preserve modification time
                    mtime = os.path.getmtime(file_path)
                    zinfo.date_time = time.localtime(mtime)[:6]
                    zinfo.compress_type = zipfile.ZIP_DEFLATED
                    # Get file permission bits
                    perms = os.stat(file_path).st_mode
                    zinfo.external_attr = (perms & 0xFFFF) << 16
                    
                    with open(file_path, 'rb') as f:
                        zipf.writestr(zinfo, f.read())
                    files_count += 1
                except Exception as e:
                    print_step(f"Could not add {rel_file_path}: {e}", "warn")

    # Get final zip size
    zip_size = zip_path.stat().st_size
    
    print_step(f"Archive created with {files_count} files.", "done")
    print_step(f"Total uncompressed source size: {format_size(total_uncompressed_size)}")
    print_step(f"Compressed ZIP size: \033[92m{format_size(zip_size)}\033[0m", "done")
    return zip_size

def create_full_package(lite_zip_path, full_zip_path):
    print_step(f"Creating Full package from Lite package: {full_zip_path} ...")
    
    # Copy Lite zip
    shutil.copy2(lite_zip_path, full_zip_path)
    
    model_name = "SmolLM2-360M-Instruct-Q4_K_M.gguf"
    model_path = ROOT / "models" / model_name
    
    if not model_path.exists():
        print_step(f"WARNING: Default model {model_name} not found at {model_path}.", "warn")
        print_step("Full release will not contain the bundled model.", "warn")
        return 0
        
    model_size = model_path.stat().st_size
    print_step(f"Appending default model {model_name} ({format_size(model_size)}) to Full ZIP...")
    
    try:
        with zipfile.ZipFile(full_zip_path, 'a', zipfile.ZIP_DEFLATED) as zipf:
            zip_entry_path = os.path.join("RIGEL-MK-I", "models", model_name)
            zinfo = zipfile.ZipInfo(zip_entry_path)
            
            mtime = os.path.getmtime(model_path)
            zinfo.date_time = time.localtime(mtime)[:6]
            zinfo.compress_type = zipfile.ZIP_DEFLATED
            
            perms = os.stat(model_path).st_mode
            zinfo.external_attr = (perms & 0xFFFF) << 16
            
            with open(model_path, 'rb') as f:
                zipf.writestr(zinfo, f.read())
                
        # Append fastembed cache if it exists in the active workspace
        embedding_cache_src = ROOT / "cache" / "models--Xenova--bge-base-en-v1.5"
        if embedding_cache_src.exists():
            print_step("Appending fastembed embedding model cache to Full ZIP for offline readiness...")
            try:
                with zipfile.ZipFile(full_zip_path, 'a', zipfile.ZIP_DEFLATED) as zipf:
                    for root_dir, sub_dirs, files in os.walk(embedding_cache_src):
                        for file in files:
                            file_path = Path(root_dir) / file
                            rel_file_path = os.path.relpath(file_path, ROOT)
                            
                            zip_entry_path = os.path.join("RIGEL-MK-I", rel_file_path)
                            zinfo = zipfile.ZipInfo(zip_entry_path)
                            
                            mtime = os.path.getmtime(file_path)
                            zinfo.date_time = time.localtime(mtime)[:6]
                            zinfo.compress_type = zipfile.ZIP_DEFLATED
                            
                            perms = os.stat(file_path).st_mode
                            zinfo.external_attr = (perms & 0xFFFF) << 16
                            
                            with open(file_path, 'rb') as f:
                                zipf.writestr(zinfo, f.read())
                print_step("Fastembed cache successfully bundled.", "done")
            except Exception as e:
                print_step(f"Failed to append fastembed cache: {e}", "error")

        full_size = full_zip_path.stat().st_size
        print_step("Full package created successfully.", "done")
        print_step(f"Compressed Full ZIP size: \033[92m{format_size(full_size)}\033[0m", "done")
        return full_size
    except Exception as e:
        print_step(f"Failed to append model to Full ZIP: {e}", "error")
        return 0

def clean_workspace():
    print_step("Cleaning build artifacts from active workspace...")
    clean_sh = ROOT / "scripts" / "clean_artifacts.sh"
    if clean_sh.exists() and os.name != 'nt':
        run_command(f'bash "{clean_sh}"', ROOT, "Failed running clean_artifacts.sh")
    else:
        # manual clean on Windows if script is run there
        target_dir = ROOT / "target"
        if target_dir.exists():
            shutil.rmtree(target_dir)
            print_step("Removed target/", "done")

def main():
    parser = argparse.ArgumentParser(description="Build, stage, and package RIGEL — MK-I into Lite and Full ZIPs.")
    parser.add_argument("--clean", action="store_true", help="Clean compilation artifacts (target/) in this directory after packaging.")
    parser.add_argument("--no-build", action="store_true", help="Skip compiling and staging; only package current workspace files.")
    parser.add_argument("--force-frontend", action="store_true", help="Force rebuilding the frontend even if dist/index.html exists.")
    
    args = parser.parse_args()
    
    print("\n\033[1;38;5;208m═══════════════════════════════════════════════════════════════════════\033[0m")
    print("\033[1m  RIGEL — MK-I Dual Release Packaging System\033[0m")
    print("\033[1;38;5;208m═══════════════════════════════════════════════════════════════════════\033[0m\n")

    initial_size = get_dir_size(ROOT)
    print_step(f"Current workspace size: {format_size(initial_size)}")

    if not args.no_build:
        check_requirements()
        build_success = build_backend()
        if not build_success:
            print_step("Backend compilation failed! Proceeding with packaging whatever is built...", "warn")
        
        build_frontend(force=args.force_frontend)
        stage_binaries()

    # Ensure output dist directory exists
    dist_dir = ROOT / "dist"
    dist_dir.mkdir(parents=True, exist_ok=True)
    
    lite_zip_path = dist_dir / LITE_ZIP_NAME
    full_zip_path = dist_dir / FULL_ZIP_NAME

    # Remove previous packages if they exist
    if lite_zip_path.exists():
        lite_zip_path.unlink()
    if full_zip_path.exists():
        full_zip_path.unlink()

    # Step 1: Create Lite Package
    print("\n\033[1m--- STEP 1: Creating Lite Package ---\033[0m")
    lite_size = zip_project(lite_zip_path, exclude_models=True)

    # Step 2: Create Full Package by copying Lite package and appending the default model
    print("\n\033[1m--- STEP 2: Creating Full Package ---\033[0m")
    full_size = create_full_package(lite_zip_path, full_zip_path)

    if args.clean:
        clean_workspace()

    print("\n\033[92m  Dual Release Packaging completed successfully!\033[0m")
    print("  Output assets directory: \033[1mdist/\033[0m")
    print(f"    - Lite (GitHub/Online):  \033[1m{LITE_ZIP_NAME}\033[0m ({format_size(lite_size)})")
    if full_size > 0:
        print(f"    - Full (Offline-ready):  \033[1m{FULL_ZIP_NAME}\033[0m ({format_size(full_size)})")
    else:
        print("    - Full (Offline-ready):  Failed to bundle default model.")
    print("  To run on the target computer, extract and double-click: ")
    print("    - \033[1mRIGEL.command\033[0m (macOS)")
    print("    - \033[1mRIGEL.bat\033[0m (Windows)\n")

if __name__ == "__main__":
    main()
