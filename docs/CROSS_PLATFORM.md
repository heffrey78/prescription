# Cross-Platform Development Guide

This guide covers cross-platform development, testing, and deployment for Prescription across Windows, macOS, and Linux.

## Overview

Prescription is built using Tauri, which provides excellent cross-platform support through:

- **Rust Backend**: Compiles to native code on all platforms
- **Web Frontend**: Uses Svelte/TypeScript for consistent UI
- **Platform Integration**: Native window management and system integration

## Development Environment Setup

### Quick Setup

Use our automated setup script:

```bash
./scripts/setup-cross-platform.sh
```

This script will:
- Install required Rust targets for cross-compilation
- Set up platform-specific dependencies
- Configure development tools
- Create optimized build configurations

### Manual Setup

#### 1. Install Rust Targets

```bash
# Add cross-compilation targets
rustup target add x86_64-unknown-linux-gnu      # Linux
rustup target add x86_64-pc-windows-msvc        # Windows
rustup target add x86_64-apple-darwin           # macOS Intel
rustup target add aarch64-apple-darwin          # macOS Apple Silicon
```

#### 2. Platform-Specific Dependencies

**Linux (Ubuntu/Debian)**:
```bash
sudo apt-get install -y \
  libgtk-3-dev \
  libgdk-pixbuf-2.0-dev \
  libpango1.0-dev \
  libcairo2-dev \
  libwebkit2gtk-4.1-dev \
  libsoup-3.0-dev \
  libjavascriptcoregtk-4.1-dev \
  pkg-config \
  build-essential
```

**macOS**:
```bash
# Install Xcode Command Line Tools
xcode-select --install

# Install Homebrew (if not present)
/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
```

**Windows**:
- Install Visual Studio 2019+ with C++ build tools
- Install Windows SDK
- Ensure Git, Node.js, and Rust are in PATH

## Building for Different Platforms

### Using Build Scripts

Our build system provides convenient scripts for cross-platform builds:

```bash
# Build for current platform
./scripts/build.sh current

# Build for specific platforms
./scripts/build.sh linux
./scripts/build.sh windows
./scripts/build.sh macos
./scripts/build.sh macos-arm

# Build for all platforms
./scripts/build.sh all

# Clean build with verbose output
./scripts/build.sh --clean --verbose all
```

### Direct npm Commands

```bash
# Platform-specific builds
npm run build:linux     # Linux x64
npm run build:windows   # Windows x64
npm run build:macos     # macOS Intel
npm run build:macos-arm # macOS Apple Silicon

# Build all platforms
npm run build:all
```

### Manual Tauri Commands

```bash
# Build for specific target
npm run tauri:build -- --target x86_64-unknown-linux-gnu
npm run tauri:build -- --target x86_64-pc-windows-msvc
npm run tauri:build -- --target x86_64-apple-darwin
npm run tauri:build -- --target aarch64-apple-darwin
```

## Testing Cross-Platform Compatibility

### Automated Testing

Use our comprehensive testing script:

```bash
# Run all compatibility tests
./scripts/test-cross-platform.sh all

# Test specific components
./scripts/test-cross-platform.sh frontend database
./scripts/test-cross-platform.sh rust-linux rust-windows

# Generate compatibility report
./scripts/test-cross-platform.sh --report-only
```

### Build Verification

Verify build artifacts and functionality:

```bash
# Verify all aspects of builds
./scripts/verify-build.sh all

# Verify specific aspects
./scripts/verify-build.sh artifacts integrity
./scripts/verify-build.sh metadata smoke

# Generate verification report
./scripts/verify-build.sh --report-only
```

### Manual Testing Checklist

#### UI/UX Testing
- [ ] Window creation and management
- [ ] Menu bar functionality (macOS) vs title bar (Windows/Linux)
- [ ] Keyboard shortcuts work correctly
- [ ] Font rendering appears correct
- [ ] High DPI display support
- [ ] Dark/light mode switching

#### Core Functionality
- [ ] Database creation and initialization
- [ ] Entry creation, editing, deletion
- [ ] Search functionality (full-text and semantic)
- [ ] AI integration (if Ollama available)
- [ ] Import/export operations
- [ ] File path handling

#### Platform-Specific Features
- [ ] **Windows**: Installer/uninstaller, registry entries
- [ ] **macOS**: App bundle structure, code signing readiness
- [ ] **Linux**: Desktop integration, AppImage functionality

## Platform-Specific Considerations

### File Paths and Storage

The application handles platform differences automatically through the `platform` module:

```rust
// Platform-specific directories are handled automatically
let platform_config = PlatformConfig::new();
let data_dir = platform_config.data_dir;
let database_path = platform_config.database_path();
```

**Default Data Locations**:
- **Windows**: `%APPDATA%\Prescription\`
- **macOS**: `~/Library/Application Support/Prescription/`
- **Linux**: `~/.local/share/prescription/` (follows XDG spec)

### UI Differences

#### Window Management
- **Windows**: Standard window controls, system tray integration
- **macOS**: Traffic light controls, menu bar integration
- **Linux**: Varies by desktop environment, follows GTK conventions

#### Keyboard Shortcuts
- **Windows/Linux**: `Ctrl+` modifiers
- **macOS**: `Cmd+` modifiers (handled automatically by Tauri)

### AI Integration

**Ollama Connection**:
- **Windows**: `http://127.0.0.1:11434` (localhost may have issues)
- **macOS**: `http://127.0.0.1:11434`
- **Linux**: `http://localhost:11434`

The platform module automatically selects the appropriate default.

## Distribution and Packaging

### Build Artifacts

Each platform produces different distribution formats:

**Linux**:
- `.deb` packages (Debian/Ubuntu)
- `.AppImage` (universal Linux)
- `.rpm` packages (future)

**Windows**:
- `.msi` installer (Windows Installer)
- `.exe` portable (NSIS)

**macOS**:
- `.app` bundle
- `.dmg` disk image

### Bundle Configuration

Platform-specific settings in `src-tauri/tauri.conf.json`:

```json
{
  "bundle": {
    "windows": {
      "certificateThumbprint": null,
      "digestAlgorithm": "sha256"
    },
    "macOS": {
      "minimumSystemVersion": "10.13"
    },
    "linux": {
      "deb": {
        "depends": [
          "libwebkit2gtk-4.1-0",
          "libgtk-3-0"
        ]
      }
    }
  }
}
```

## Continuous Integration

### GitHub Actions

Example workflow for cross-platform builds:

```yaml
name: Cross-Platform Build

on: [push, pull_request]

jobs:
  build:
    strategy:
      matrix:
        platform: [ubuntu-latest, windows-latest, macos-latest]
    
    runs-on: ${{ matrix.platform }}
    
    steps:
      - uses: actions/checkout@v3
      
      - name: Setup Node.js
        uses: actions/setup-node@v3
        with:
          node-version: '18'
          
      - name: Setup Rust
        uses: actions-rs/toolchain@v1
        with:
          toolchain: stable
          
      - name: Install dependencies (Linux)
        if: matrix.platform == 'ubuntu-latest'
        run: |
          sudo apt-get update
          sudo apt-get install -y libgtk-3-dev libwebkit2gtk-4.1-dev
          
      - name: Install npm dependencies
        run: npm install
        
      - name: Build application
        run: npm run tauri:build
        
      - name: Upload artifacts
        uses: actions/upload-artifact@v3
        with:
          name: app-${{ matrix.platform }}
          path: src-tauri/target/release/bundle
```

## Troubleshooting

### Common Cross-Platform Issues

#### Path Separators
```rust
// ✅ Use PathBuf for cross-platform paths
use std::path::PathBuf;
let path = PathBuf::from("data").join("file.db");

// ❌ Don't hardcode path separators
let path = "data/file.db"; // Won't work on Windows
```

#### File Permissions
```rust
// ✅ Check permissions properly
if std::fs::metadata(&path)?.permissions().readonly() {
    // Handle read-only file
}

// ❌ Don't assume Unix permissions
// chmod operations won't work on Windows
```

#### Environment Variables
```rust
// ✅ Use appropriate environment variables per platform
let home = if cfg!(windows) {
    std::env::var("USERPROFILE")
} else {
    std::env::var("HOME")
}.expect("Could not find home directory");

// ✅ Or use the platform module
let config = PlatformConfig::new();
let data_dir = config.data_dir;
```

### Build Issues

#### Missing Dependencies
- **Linux**: Install GTK and WebKit development packages
- **Windows**: Ensure Visual Studio C++ tools are installed
- **macOS**: Install Xcode Command Line Tools

#### Target Not Available
```bash
# Install missing Rust target
rustup target add <target-triple>

# List available targets
rustup target list
```

#### Linker Errors
- **Windows**: Install Windows SDK
- **macOS**: Update Xcode Command Line Tools
- **Linux**: Install `build-essential` or equivalent

### Runtime Issues

#### Library Loading
- **Linux**: Check library dependencies with `ldd`
- **Windows**: Use Dependency Walker for DLL issues
- **macOS**: Check with `otool -L`

#### Database Permissions
Ensure the application can write to its data directory:
```bash
# Check permissions
ls -la ~/.local/share/prescription/  # Linux
ls -la ~/Library/Application\ Support/Prescription/  # macOS
```

## Performance Optimization

### Platform-Specific Optimizations

**Windows**:
- Enable link-time optimization (LTO)
- Use Windows-specific compiler flags
- Consider Windows Defender exclusions for development

**macOS**:
- Optimize for both Intel and Apple Silicon
- Use macOS-specific frameworks when beneficial
- Consider App Nap and memory pressure handling

**Linux**:
- Optimize for different desktop environments
- Consider different distributions' package managers
- Handle varying system libraries gracefully

### Build Configuration

```toml
# Cargo.toml - Platform-specific optimizations
[profile.release]
opt-level = 3
lto = true
codegen-units = 1

[target.x86_64-pc-windows-msvc]
rustflags = ["-C", "target-feature=+sse3,+ssse3"]

[target.x86_64-apple-darwin]
rustflags = ["-C", "target-cpu=native"]

[target.aarch64-apple-darwin]
rustflags = ["-C", "target-cpu=native"]
```

## Best Practices

### Code Organization
- Use feature flags for platform-specific code
- Implement platform abstractions in dedicated modules
- Test platform-specific paths with automated tests

### Documentation
- Document platform differences clearly
- Provide platform-specific installation instructions
- Include troubleshooting for each platform

### Testing
- Test on real hardware when possible
- Use virtual machines for cross-platform testing
- Automate compatibility testing in CI/CD

### User Experience
- Follow platform UI/UX conventions
- Use appropriate keyboard shortcuts
- Handle platform differences transparently

---

For more information about specific platforms or deployment strategies, see our [Installation Guide](./INSTALLATION.md) or [Contributing Guide](../CONTRIBUTING.md).