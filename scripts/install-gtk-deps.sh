#!/bin/bash

echo "=== Installing GTK Development Dependencies ==="
echo "System: $(lsb_release -d | cut -f2)"
echo

# Check if running as root or with sudo
if [ "$EUID" -ne 0 ]; then
    echo "This script requires sudo privileges to install packages."
    echo "Please run with: sudo $0"
    exit 1
fi

echo "Updating package lists..."
apt-get update

echo
echo "Installing GTK development packages..."
apt-get install -y \
    libgtk-3-dev \
    libgdk-pixbuf-2.0-dev \
    libpango1.0-dev \
    libcairo2-dev \
    libwebkit2gtk-4.1-dev \
    libsoup-3.0-dev \
    libjavascriptcoregtk-4.1-dev \
    pkg-config

if [ $? -eq 0 ]; then
    echo
    echo "✓ Installation completed successfully"
    echo
    echo "Verifying installation..."
    
    # Run the check script to verify
    if [ -f "$(dirname "$0")/check-gtk-deps.sh" ]; then
        "$(dirname "$0")/check-gtk-deps.sh"
    else
        # Inline verification if check script not found
        if pkg-config --exists gdk-3.0 gtk+-3.0; then
            echo "✓ GTK development libraries verified"
            echo "  GTK+ version: $(pkg-config --modversion gtk+-3.0)"
            echo "  GDK version: $(pkg-config --modversion gdk-3.0)"
        else
            echo "✗ Verification failed - pkg-config cannot find GTK libraries"
            exit 1
        fi
    fi
else
    echo "✗ Installation failed"
    exit 1
fi

echo
echo "You can now compile Tauri with window state persistence support."
echo "Next steps:"
echo "1. Add tauri-plugin-window-state to Cargo.toml"
echo "2. Enable plugin in src-tauri/src/lib.rs"
echo "3. Test compilation with: cd src-tauri && cargo check"