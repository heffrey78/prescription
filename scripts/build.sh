#!/bin/bash

# Cross-platform build script for Prescription
# Supports building for Linux, Windows, and macOS from Linux host

set -e

PROJECT_NAME="prescription"
VERSION=$(node -p "require('./package.json').version")
BUILD_DIR="dist-builds"
CURRENT_PLATFORM=$(uname -s | tr '[:upper:]' '[:lower:]')

echo "=== Prescription Build Script ==="
echo "Version: $VERSION"
echo "Current platform: $CURRENT_PLATFORM"
echo

# Function to check if a Rust target is installed
check_target() {
    local target=$1
    if rustup target list --installed | grep -q "^$target\$"; then
        echo "✓ Target $target is installed"
        return 0
    else
        echo "⚠ Target $target is not installed"
        return 1
    fi
}

# Function to install a Rust target
install_target() {
    local target=$1
    echo "Installing Rust target: $target"
    rustup target add "$target"
}

# Function to build for a specific target
build_target() {
    local target=$1
    local platform_name=$2
    
    echo
    echo "=== Building for $platform_name ($target) ==="
    
    if ! check_target "$target"; then
        read -p "Install target $target? (y/N): " -n 1 -r
        echo
        if [[ $REPLY =~ ^[Yy]$ ]]; then
            install_target "$target"
        else
            echo "Skipping $platform_name build"
            return 1
        fi
    fi
    
    # Sync versions before building
    npm run version:sync
    
    # Build for target
    echo "Building..."
    npm run tauri:build -- --target "$target"
    
    if [ $? -eq 0 ]; then
        echo "✅ $platform_name build completed successfully"
        
        # Create organized build directory
        mkdir -p "$BUILD_DIR/$platform_name"
        
        # Copy build artifacts based on platform
        case "$target" in
            *linux*)
                if [ -d "src-tauri/target/$target/release/bundle" ]; then
                    cp -r "src-tauri/target/$target/release/bundle"/* "$BUILD_DIR/$platform_name/"
                fi
                ;;
            *windows*)
                if [ -d "src-tauri/target/$target/release/bundle" ]; then
                    cp -r "src-tauri/target/$target/release/bundle"/* "$BUILD_DIR/$platform_name/"
                fi
                ;;
            *darwin*)
                if [ -d "src-tauri/target/$target/release/bundle" ]; then
                    cp -r "src-tauri/target/$target/release/bundle"/* "$BUILD_DIR/$platform_name/"
                fi
                ;;
        esac
        
        return 0
    else
        echo "❌ $platform_name build failed"
        return 1
    fi
}

# Function to show usage
show_usage() {
    echo "Usage: $0 [OPTIONS] [TARGETS...]"
    echo
    echo "Options:"
    echo "  -h, --help     Show this help message"
    echo "  -c, --clean    Clean build directory before building"
    echo "  -v, --verbose  Enable verbose output"
    echo
    echo "Targets:"
    echo "  linux          Build for Linux (x86_64-unknown-linux-gnu)"
    echo "  windows        Build for Windows (x86_64-pc-windows-msvc)"
    echo "  macos          Build for macOS Intel (x86_64-apple-darwin)"
    echo "  macos-arm      Build for macOS Apple Silicon (aarch64-apple-darwin)"
    echo "  all            Build for all supported platforms"
    echo "  current        Build for current platform only"
    echo
    echo "Examples:"
    echo "  $0 linux                    # Build for Linux only"
    echo "  $0 linux windows            # Build for Linux and Windows"
    echo "  $0 --clean all              # Clean and build for all platforms"
    echo "  $0 current                  # Build for current platform"
}

# Parse command line arguments
CLEAN=false
VERBOSE=false
TARGETS=()

while [[ $# -gt 0 ]]; do
    case $1 in
        -h|--help)
            show_usage
            exit 0
            ;;
        -c|--clean)
            CLEAN=true
            shift
            ;;
        -v|--verbose)
            VERBOSE=true
            shift
            ;;
        linux|windows|macos|macos-arm|all|current)
            TARGETS+=("$1")
            shift
            ;;
        *)
            echo "Unknown option: $1"
            show_usage
            exit 1
            ;;
    esac
done

# Default to current platform if no targets specified
if [ ${#TARGETS[@]} -eq 0 ]; then
    TARGETS=("current")
fi

# Clean build directory if requested
if [ "$CLEAN" = true ]; then
    echo "🧹 Cleaning build directory..."
    rm -rf "$BUILD_DIR"
    mkdir -p "$BUILD_DIR"
fi

# Enable verbose output if requested
if [ "$VERBOSE" = true ]; then
    set -x
fi

# Check prerequisites
echo "Checking prerequisites..."

# Check Node.js and npm
if ! command -v node &> /dev/null; then
    echo "❌ Node.js is not installed"
    exit 1
fi

if ! command -v npm &> /dev/null; then
    echo "❌ npm is not installed"  
    exit 1
fi

# Check Rust and Cargo
if ! command -v rustc &> /dev/null; then
    echo "❌ Rust is not installed"
    exit 1
fi

if ! command -v cargo &> /dev/null; then
    echo "❌ Cargo is not installed"
    exit 1
fi

# Check Tauri CLI
if ! npm list @tauri-apps/cli &> /dev/null; then
    echo "❌ Tauri CLI is not installed"
    exit 1
fi

echo "✅ All prerequisites satisfied"

# Install npm dependencies
echo
echo "📦 Installing dependencies..."
npm install

# Process build targets
SUCCESS_COUNT=0
TOTAL_COUNT=0

for target in "${TARGETS[@]}"; do
    case "$target" in
        linux)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if build_target "x86_64-unknown-linux-gnu" "Linux"; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        windows)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if build_target "x86_64-pc-windows-msvc" "Windows"; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        macos)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if build_target "x86_64-apple-darwin" "macOS-Intel"; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        macos-arm)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if build_target "aarch64-apple-darwin" "macOS-ARM"; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        all)
            for subtarget in linux windows macos macos-arm; do
                TOTAL_COUNT=$((TOTAL_COUNT + 1))
                case "$subtarget" in
                    linux) 
                        if build_target "x86_64-unknown-linux-gnu" "Linux"; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                    windows)
                        if build_target "x86_64-pc-windows-msvc" "Windows"; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                    macos)
                        if build_target "x86_64-apple-darwin" "macOS-Intel"; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                    macos-arm)
                        if build_target "aarch64-apple-darwin" "macOS-ARM"; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                esac
            done
            ;;
        current)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            case "$CURRENT_PLATFORM" in
                linux)
                    if build_target "x86_64-unknown-linux-gnu" "Linux-Current"; then
                        SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                    fi
                    ;;
                darwin)
                    # Detect architecture
                    if [ "$(uname -m)" = "arm64" ]; then
                        if build_target "aarch64-apple-darwin" "macOS-ARM-Current"; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                    else
                        if build_target "x86_64-apple-darwin" "macOS-Intel-Current"; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                    fi
                    ;;
                *)
                    echo "❌ Unsupported current platform: $CURRENT_PLATFORM"
                    ;;
            esac
            ;;
        *)
            echo "❌ Unknown target: $target"
            ;;
    esac
done

# Summary
echo
echo "=== Build Summary ==="
echo "Successful builds: $SUCCESS_COUNT/$TOTAL_COUNT"

if [ -d "$BUILD_DIR" ] && [ "$(ls -A "$BUILD_DIR")" ]; then
    echo "Build artifacts located in: $BUILD_DIR"
    echo
    echo "Contents:"
    ls -la "$BUILD_DIR"
fi

if [ $SUCCESS_COUNT -eq $TOTAL_COUNT ]; then
    echo "🎉 All builds completed successfully!"
    exit 0
else
    echo "⚠ Some builds failed"
    exit 1
fi