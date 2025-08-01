# Installation Guide

This guide covers installation of Prescription on Windows, macOS, and Linux platforms.

## System Requirements

### Minimum Requirements
- **RAM**: 4 GB (8 GB recommended)
- **Storage**: 2 GB available space
- **OS Versions**:
  - Windows 10 (64-bit) or later
  - macOS 10.13 High Sierra or later
  - Linux (64-bit) with glibc 2.31+

### Recommended Requirements
- **RAM**: 8 GB or more
- **Storage**: 5 GB available space
- **GPU**: Optional, for accelerated AI processing

## Pre-built Binaries

### Windows

1. **Download**: Get the latest `.msi` installer from the [releases page](https://github.com/prescription/prescription/releases)
2. **Install**: Double-click the `.msi` file and follow the installation wizard
3. **Run**: Find "Prescription" in your Start Menu or desktop shortcut

**Alternative: Portable Version**
- Download the `.exe` file from releases
- No installation required - just run the executable

### macOS

1. **Download**: Get the latest `.dmg` file from the [releases page](https://github.com/prescription/prescription/releases)
2. **Install**: 
   - Open the `.dmg` file
   - Drag "Prescription" to your Applications folder
3. **First Run**: 
   - Right-click the app and select "Open" (required for unsigned apps)
   - Or run: `xattr -d com.apple.quarantine /Applications/Prescription.app`

### Linux

#### AppImage (Recommended - Universal)
1. **Download**: Get the `.AppImage` file from the [releases page](https://github.com/prescription/prescription/releases)
2. **Make Executable**: `chmod +x Prescription-*.AppImage`
3. **Run**: `./Prescription-*.AppImage`

#### Debian/Ubuntu (.deb package)
```bash
# Download the .deb file, then:
sudo dpkg -i prescription_*.deb
sudo apt-get install -f  # Fix dependencies if needed
```

#### Arch Linux (AUR)
```bash
# Using yay or your preferred AUR helper:
yay -S prescription

# Or manually:
git clone https://aur.archlinux.org/prescription.git
cd prescription
makepkg -si
```

#### Fedora/CentOS/RHEL
```bash
# Download the .rpm file (when available), then:
sudo rpm -i prescription-*.rpm
```

## Building from Source

### Prerequisites

#### All Platforms
- **Node.js**: v18+ ([nodejs.org](https://nodejs.org))
- **Rust**: Latest stable ([rustup.rs](https://rustup.rs))
- **Git**: Latest version

#### Linux Additional Requirements
```bash
# Ubuntu/Debian
sudo apt-get update
sudo apt-get install -y libgtk-3-dev libgdk-pixbuf-2.0-dev libpango1.0-dev \
    libcairo2-dev libwebkit2gtk-4.1-dev libsoup-3.0-dev \
    libjavascriptcoregtk-4.1-dev pkg-config build-essential

# Fedora/CentOS
sudo dnf install gtk3-devel gdk-pixbuf2-devel pango-devel cairo-devel \
    webkit2gtk4.1-devel libsoup3-devel javascriptcoregtk4.1-devel \
    pkgconf gcc gcc-c++

# Arch Linux
sudo pacman -S gtk3 gdk-pixbuf2 pango cairo webkit2gtk-4.1 libsoup3 pkgconf base-devel
```

#### Windows Additional Requirements
- **Visual Studio**: 2019 or later with C++ build tools
- **Windows SDK**: Latest version

#### macOS Additional Requirements
- **Xcode Command Line Tools**: `xcode-select --install`

### Build Steps

1. **Clone Repository**:
   ```bash
   git clone https://github.com/prescription/prescription.git
   cd prescription
   ```

2. **Setup Development Environment**:
   ```bash
   # Automated setup (recommended)
   ./scripts/setup-cross-platform.sh
   
   # Or manual setup:
   npm install
   rustup target add x86_64-unknown-linux-gnu  # Add other targets as needed
   ```

3. **Build Application**:
   ```bash
   # Development build
   npm run tauri:dev
   
   # Production build
   npm run tauri:build
   
   # Cross-platform builds
   ./scripts/build.sh all  # Build for all platforms
   ./scripts/build.sh linux windows  # Build for specific platforms
   ```

4. **Find Build Artifacts**:
   - **Linux**: `src-tauri/target/release/bundle/`
   - **Windows**: `src-tauri/target/release/bundle/msi/`
   - **macOS**: `src-tauri/target/release/bundle/macos/`

## Configuration

### First Launch

1. **Data Directory**: Prescription will create its data directory on first launch:
   - **Windows**: `%APPDATA%\Prescription\`
   - **macOS**: `~/Library/Application Support/Prescription/`
   - **Linux**: `~/.local/share/prescription/`

2. **Database**: SQLite database will be created automatically at:
   - `{data_directory}/prescription.db`

### AI Integration (Optional)

Prescription supports local AI processing via Ollama:

1. **Install Ollama**: Visit [ollama.ai](https://ollama.ai) and follow installation instructions
2. **Download Models**: 
   ```bash
   ollama pull llama2  # Example model
   ollama pull nomic-embed-text  # For embeddings
   ```
3. **Configure in Prescription**: The app will automatically detect Ollama if it's running

## Troubleshooting

### Common Issues

#### Windows
- **"Windows protected your PC"**: Click "More info" → "Run anyway" (for unsigned builds)
- **Missing DLLs**: Install [Visual C++ Redistributable](https://docs.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist)

#### macOS
- **"App can't be opened"**: Run `xattr -d com.apple.quarantine /Applications/Prescription.app`
- **Gatekeeper issues**: Right-click app → Open, or disable Gatekeeper temporarily

#### Linux
- **AppImage won't run**: 
  - Make executable: `chmod +x Prescription-*.AppImage`
  - Install FUSE: `sudo apt install libfuse2` (Ubuntu) or `sudo dnf install fuse-libs` (Fedora)
- **Missing GTK libraries**: Install development packages listed above
- **Database permissions**: Ensure `~/.local/share/prescription/` is writable

### Getting Help

1. **Check Logs**:
   - **Windows**: `%LOCALAPPDATA%\Prescription\Logs\prescription.log`
   - **macOS**: `~/Library/Logs/Prescription/prescription.log`
   - **Linux**: `~/.cache/prescription/logs/prescription.log`

2. **System Information**: Use the built-in "Help" → "System Information" menu

3. **Report Issues**: Visit our [GitHub Issues](https://github.com/prescription/prescription/issues) page

### Performance Optimization

#### AI Processing
- **RAM**: Ensure 8GB+ for smooth AI operations
- **Models**: Smaller models (7B parameters) work better on consumer hardware
- **Ollama Configuration**: 
  ```bash
  # Set memory limit (example: 4GB)
  export OLLAMA_MAX_LOADED_MODELS=1
  export OLLAMA_MAX_VRAM=4096M
  ```

#### Storage
- **SSD Recommended**: For faster database operations
- **Regular Cleanup**: Use "Tools" → "Optimize Database" periodically

## Updating

### Pre-built Binaries
- **Automatic Updates**: Check "Help" → "Check for Updates"
- **Manual Updates**: Download latest release and install over existing

### Source Builds
```bash
git pull origin main
npm install  # Update dependencies
npm run tauri:build  # Rebuild
```

## Uninstalling

### Windows
- Use "Add or Remove Programs" in Windows Settings
- Or run the uninstaller from the installation directory

### macOS
- Drag "Prescription" from Applications to Trash
- Remove data: `rm -rf ~/Library/Application\ Support/Prescription`

### Linux
```bash
# AppImage: Just delete the file
rm Prescription-*.AppImage

# Package installs:
sudo apt remove prescription  # Debian/Ubuntu
sudo dnf remove prescription  # Fedora
yay -R prescription          # Arch Linux

# Remove data directory:
rm -rf ~/.local/share/prescription
```

## Security Considerations

### Data Privacy
- All data stored locally - no cloud sync by default
- Database is unencrypted SQLite (encryption planned for future release)
- AI processing happens entirely offline when using Ollama

### Network Access
- Only required for:
  - Software updates (optional)
  - Ollama model downloads (optional)
  - External AI services (if configured)

### Permissions
- **File System**: Read/write to data directory only
- **Network**: HTTP/HTTPS for updates and AI services only
- **System**: No elevated privileges required

---

For more detailed information, see our [Documentation](./README.md) or visit the [project website](https://prescription.app).