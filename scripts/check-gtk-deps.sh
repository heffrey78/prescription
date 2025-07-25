#!/bin/bash

echo "=== GTK Development Dependencies Check ==="
echo "System: $(lsb_release -d | cut -f2)"
echo

echo "Checking required packages..."

packages=(
    "libgtk-3-dev"
    "libgdk-pixbuf-2.0-dev" 
    "libpango1.0-dev"
    "libcairo2-dev"
    "libwebkit2gtk-4.1-dev"
    "libsoup-3.0-dev"
    "libjavascriptcoregtk-4.1-dev"
    "pkg-config"
)

missing_packages=()

for package in "${packages[@]}"; do
    if dpkg -l "$package" 2>/dev/null | grep -q "^ii"; then
        echo "✓ $package - installed"
    else
        echo "✗ $package - missing"
        missing_packages+=("$package")
    fi
done

echo

if [ ${#missing_packages[@]} -eq 0 ]; then
    echo "✓ All GTK development packages are installed"
    
    echo "Verifying pkg-config can find GTK libraries..."
    if pkg-config --exists gdk-3.0; then
        echo "✓ gdk-3.0 found"
        echo "  Version: $(pkg-config --modversion gdk-3.0)"
        echo "  Cflags: $(pkg-config --cflags gdk-3.0)"
    else
        echo "✗ gdk-3.0 not found by pkg-config"
        exit 1
    fi
    
    if pkg-config --exists gtk+-3.0; then
        echo "✓ gtk+-3.0 found"
        echo "  Version: $(pkg-config --modversion gtk+-3.0)"
    else
        echo "✗ gtk+-3.0 not found by pkg-config"
        exit 1
    fi
    
    echo "Checking WebKit libraries..."
    if pkg-config --exists webkit2gtk-4.1; then
        echo "✓ webkit2gtk-4.1 found"
        echo "  Version: $(pkg-config --modversion webkit2gtk-4.1)"
    else
        echo "✗ webkit2gtk-4.1 not found by pkg-config"
        exit 1
    fi
    
    if pkg-config --exists javascriptcoregtk-4.1; then
        echo "✓ javascriptcoregtk-4.1 found"
        echo "  Version: $(pkg-config --modversion javascriptcoregtk-4.1)"  
    else
        echo "✗ javascriptcoregtk-4.1 not found by pkg-config"
        exit 1
    fi
    
    if pkg-config --exists libsoup-3.0; then
        echo "✓ libsoup-3.0 found"
        echo "  Version: $(pkg-config --modversion libsoup-3.0)"
    else
        echo "✗ libsoup-3.0 not found by pkg-config"
        exit 1
    fi
    
    echo
    echo "✓ All dependencies satisfied for Tauri GTK compilation"
    exit 0
else
    echo "✗ Missing packages: ${missing_packages[*]}"
    echo
    echo "To install missing packages, run:"
    echo "sudo apt-get update"
    echo "sudo apt-get install -y ${missing_packages[*]}"
    exit 1
fi