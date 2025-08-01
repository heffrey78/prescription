#!/bin/bash

# Cross-platform development setup script for Prescription
# Installs required tools and dependencies for building on all platforms

set -e

CURRENT_PLATFORM=$(uname -s | tr '[:upper:]' '[:lower:]')
ARCH=$(uname -m)

echo "=== Prescription Cross-Platform Setup ==="
echo "Platform: $CURRENT_PLATFORM ($ARCH)"
echo

# Function to check if command exists
command_exists() {
    command -v "$1" >/dev/null 2>&1
}

# Function to install Rust targets
install_rust_targets() {
    echo "=== Installing Rust Cross-Compilation Targets ==="
    
    local targets=(
        "x86_64-unknown-linux-gnu"
        "x86_64-pc-windows-msvc"
        "x86_64-apple-darwin"
        "aarch64-apple-darwin"
    )
    
    for target in "${targets[@]}"; do
        if rustup target list --installed | grep -q "^$target\$"; then
            echo "✓ $target already installed"
        else
            echo "Installing $target..."
            rustup target add "$target"
            echo "✓ $target installed"
        fi
    done
    
    echo
}

# Function to setup Linux dependencies
setup_linux_deps() {
    echo "=== Setting up Linux Dependencies ==="
    
    # Detect Linux distribution
    if [ -f /etc/debian_version ]; then
        echo "Detected Debian/Ubuntu system"
        
        # Update package lists
        echo "Updating package lists..."
        sudo apt-get update
        
        # Install GTK and WebKit development libraries
        local packages=(
            "libgtk-3-dev"
            "libgdk-pixbuf-2.0-dev"
            "libpango1.0-dev"
            "libcairo2-dev"
            "libwebkit2gtk-4.1-dev"
            "libsoup-3.0-dev"
            "libjavascriptcoregtk-4.1-dev"
            "pkg-config"
            "build-essential"
            "curl"
            "wget"
            "file"
        )
        
        echo "Installing required packages..."
        sudo apt-get install -y "${packages[@]}"
        
        echo "✓ Linux dependencies installed"
        
    elif [ -f /etc/redhat-release ]; then
        echo "Detected Red Hat/CentOS/Fedora system"
        
        if command_exists dnf; then
            PKG_MANAGER="dnf"
        elif command_exists yum; then
            PKG_MANAGER="yum"
        else
            echo "❌ Neither dnf nor yum found"
            exit 1
        fi
        
        local packages=(
            "gtk3-devel"
            "gdk-pixbuf2-devel"
            "pango-devel"
            "cairo-devel"
            "webkit2gtk4.1-devel"
            "libsoup3-devel"
            "javascriptcoregtk4.1-devel"
            "pkgconfig"
            "gcc"
            "gcc-c++"
            "make"
            "curl"
            "wget"
            "file"
        )
        
        echo "Installing required packages with $PKG_MANAGER..."
        sudo $PKG_MANAGER install -y "${packages[@]}"
        
        echo "✓ Linux dependencies installed"
        
    elif [ -f /etc/arch-release ]; then
        echo "Detected Arch Linux system"
        
        local packages=(
            "gtk3"
            "gdk-pixbuf2"
            "pango"
            "cairo"
            "webkit2gtk-4.1"
            "libsoup3"
            "pkgconf"
            "base-devel"
            "curl"
            "wget"
            "file"
        )
        
        echo "Installing required packages..."
        sudo pacman -S --needed "${packages[@]}"
        
        echo "✓ Linux dependencies installed"
        
    else
        echo "⚠ Unknown Linux distribution - please install GTK3 and WebKit2GTK development packages manually"
    fi
    
    echo
}

# Function to setup macOS dependencies
setup_macos_deps() {
    echo "=== Setting up macOS Dependencies ==="
    
    # Check if Xcode Command Line Tools are installed
    if ! xcode-select -p &> /dev/null; then
        echo "Installing Xcode Command Line Tools..."
        xcode-select --install
        echo "Please complete the Xcode Command Line Tools installation and run this script again"
        exit 1
    else
        echo "✓ Xcode Command Line Tools installed"
    fi
    
    # Install Homebrew if not present
    if ! command_exists brew; then
        echo "Installing Homebrew..."
        /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
    else
        echo "✓ Homebrew installed"
    fi
    
    # Update Homebrew
    echo "Updating Homebrew..."
    brew update
    
    echo "✓ macOS dependencies ready"
    echo
}

# Function to setup Windows dependencies (for WSL/MSYS2)
setup_windows_deps() {
    echo "=== Setting up Windows Dependencies ==="
    
    if [[ "$CURRENT_PLATFORM" == *"mingw"* ]] || [[ "$CURRENT_PLATFORM" == *"msys"* ]]; then
        echo "Detected MSYS2/MinGW environment"
        
        # Install required packages via pacman
        local packages=(
            "mingw-w64-x86_64-gtk3"
            "mingw-w64-x86_64-webkit2gtk"
            "mingw-w64-x86_64-pkg-config"
            "mingw-w64-x86_64-gcc"
            "mingw-w64-x86_64-make"
        )
        
        echo "Installing required packages..."
        pacman -S --needed "${packages[@]}"
        
        echo "✓ Windows dependencies installed"
        
    elif command_exists wsl.exe; then
        echo "Detected WSL environment - please ensure you have Visual Studio with C++ tools installed on Windows"
        echo "Recommended components:"
        echo "- MSVC v143 - VS 2022 C++ x64/x86 build tools"
        echo "- Windows 11/10 SDK"
        echo "- CMake tools for Visual Studio"
        
    else
        echo "For native Windows development, please install:"
        echo "- Visual Studio 2022 with C++ development tools"
        echo "- Windows SDK"
        echo "- Git for Windows"
        echo "- Node.js"
        echo "- Rust (via rustup-init.exe)"
    fi
    
    echo
}

# Function to verify Node.js and npm
verify_nodejs() {
    echo "=== Verifying Node.js and npm ==="
    
    if ! command_exists node; then
        echo "❌ Node.js is not installed"
        echo "Please install Node.js from: https://nodejs.org/"
        exit 1
    fi
    
    if ! command_exists npm; then
        echo "❌ npm is not installed"
        echo "npm should come with Node.js - please reinstall Node.js"
        exit 1
    fi
    
    local node_version=$(node --version)
    local npm_version=$(npm --version)
    
    echo "✓ Node.js: $node_version"
    echo "✓ npm: $npm_version"
    
    # Check Node.js version (require v18+)
    local node_major=$(echo "$node_version" | sed 's/v\([0-9]*\).*/\1/')
    if [ "$node_major" -lt 18 ]; then
        echo "⚠ Node.js v18+ is recommended (current: $node_version)"
    fi
    
    echo
}

# Function to verify Rust and Cargo
verify_rust() {
    echo "=== Verifying Rust and Cargo ==="
    
    if ! command_exists rustc; then
        echo "❌ Rust is not installed"
        echo "Please install Rust from: https://rustup.rs/"
        exit 1
    fi
    
    if ! command_exists cargo; then
        echo "❌ Cargo is not installed"
        echo "cargo should come with Rust - please reinstall Rust"
        exit 1
    fi
    
    if ! command_exists rustup; then
        echo "❌ rustup is not installed"
        echo "Please install Rust via rustup from: https://rustup.rs/"
        exit 1
    fi
    
    local rust_version=$(rustc --version)
    local cargo_version=$(cargo --version)
    local rustup_version=$(rustup --version)
    
    echo "✓ Rust: $rust_version"
    echo "✓ Cargo: $cargo_version"
    echo "✓ rustup: $rustup_version"
    
    echo
}

# Function to install additional tools
install_additional_tools() {
    echo "=== Installing Additional Development Tools ==="
    
    # Install Tauri CLI globally if not present
    if ! npm list -g @tauri-apps/cli &> /dev/null; then
        echo "Installing Tauri CLI globally..."
        npm install -g @tauri-apps/cli
        echo "✓ Tauri CLI installed"
    else
        echo "✓ Tauri CLI already installed"
    fi
    
    # Install cross-compilation helpers for Rust
    if ! command_exists cross; then
        echo "Installing cross for easier cross-compilation..."
        cargo install cross
        echo "✓ cross installed"
    else
        echo "✓ cross already installed"
    fi
    
    echo
}

# Function to create development configuration
create_dev_config() {
    echo "=== Creating Development Configuration ==="
    
    # Create .cargo/config.toml for cross-compilation settings
    mkdir -p .cargo
    
    cat > .cargo/config.toml << 'EOF'
# Cross-compilation configuration for Prescription

[target.x86_64-pc-windows-msvc]
linker = "lld-link"

[target.aarch64-apple-darwin]
linker = "aarch64-apple-darwin-clang"

[target.x86_64-apple-darwin]
linker = "x86_64-apple-darwin-clang"

# Enable faster builds during development
[build]
rustflags = ["-C", "link-arg=-fuse-ld=lld"]

[profile.dev]
# Faster linking
incremental = true
EOF
    
    echo "✓ Created .cargo/config.toml"
    
    # Create .vscode settings for cross-platform development
    mkdir -p .vscode
    
    cat > .vscode/settings.json << 'EOF'
{
    "rust-analyzer.cargo.target": "x86_64-unknown-linux-gnu",
    "rust-analyzer.checkOnSave.command": "clippy",
    "rust-analyzer.checkOnSave.extraArgs": ["--target-dir", "target/analyzer"],
    "files.associations": {
        "*.rs": "rust"
    },
    "search.exclude": {
        "**/target": true,
        "**/node_modules": true,
        "**/dist": true,
        "**/dist-builds": true
    },
    "typescript.preferences.importModuleSpecifier": "relative"
}
EOF
    
    echo "✓ Created .vscode/settings.json"
    
    echo
}

# Function to show summary
show_summary() {
    echo "=== Setup Summary ==="
    echo
    echo "✅ Cross-platform development environment configured!"
    echo
    echo "Available build targets:"
    rustup target list --installed | grep -E "(linux|windows|darwin)" | sed 's/^/  - /'
    echo
    echo "Next steps:"
    echo "  1. Install project dependencies: npm install"
    echo "  2. Test cross-platform compilation: ./scripts/test-cross-platform.sh"
    echo "  3. Build for specific platforms: ./scripts/build.sh [target]"
    echo "  4. Check GTK dependencies (Linux): ./scripts/check-gtk-deps.sh"
    echo
    echo "For more information, see the project README and documentation."
}

# Main setup process
echo "Starting cross-platform setup..."
echo

# Verify prerequisites
verify_nodejs
verify_rust

# Install Rust targets for cross-compilation
install_rust_targets

# Setup platform-specific dependencies
case "$CURRENT_PLATFORM" in
    linux)
        setup_linux_deps
        ;;
    darwin)
        setup_macos_deps
        ;;
    mingw*|msys*|cygwin*)
        setup_windows_deps
        ;;
    *)
        echo "⚠ Unknown platform: $CURRENT_PLATFORM"
        echo "Manual setup may be required"
        ;;
esac

# Install additional development tools
install_additional_tools

# Create development configuration
create_dev_config

# Show summary
show_summary

echo "🎉 Cross-platform setup completed successfully!"