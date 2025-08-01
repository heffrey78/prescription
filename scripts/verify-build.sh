#!/bin/bash

# Automated build verification script for Prescription
# Verifies build artifacts, functionality, and platform compatibility

set -e

PROJECT_NAME="prescription"
BUILD_DIR="dist-builds"
VERIFY_DIR="verify-results"
CURRENT_PLATFORM=$(uname -s | tr '[:upper:]' '[:lower:]')

echo "=== Prescription Build Verification ==="
echo "Current platform: $CURRENT_PLATFORM"
echo "Build directory: $BUILD_DIR"
echo "Verification directory: $VERIFY_DIR"
echo

# Create verification results directory
mkdir -p "$VERIFY_DIR"

# Function to log verification results
log_verification() {
    local test_name=$1
    local result=$2
    local message=$3
    local timestamp=$(date -u +"%Y-%m-%d %H:%M:%S UTC")
    
    echo "[$timestamp] $test_name: $result - $message" | tee -a "$VERIFY_DIR/verification-results.log"
    
    if [ "$result" = "PASS" ]; then
        echo "✅ $test_name: $message"
    elif [ "$result" = "WARN" ]; then
        echo "⚠️ $test_name: $message"
    else
        echo "❌ $test_name: $message"
    fi
}

# Function to verify build artifacts exist
verify_build_artifacts() {
    echo
    echo "=== Verifying Build Artifacts ==="
    
    local platforms=("Linux" "Windows" "macOS-Intel" "macOS-ARM")
    local found_artifacts=0
    
    for platform in "${platforms[@]}"; do
        local platform_dir="$BUILD_DIR/$platform"
        
        if [ -d "$platform_dir" ]; then
            echo "Checking $platform artifacts..."
            
            case "$platform" in
                Linux)
                    # Check for Linux artifacts
                    if [ -d "$platform_dir/deb" ] || [ -d "$platform_dir/appimage" ]; then
                        local deb_files=$(find "$platform_dir" -name "*.deb" 2>/dev/null | wc -l)
                        local appimage_files=$(find "$platform_dir" -name "*.AppImage" 2>/dev/null | wc -l)
                        
                        if [ "$deb_files" -gt 0 ] || [ "$appimage_files" -gt 0 ]; then
                            log_verification "ARTIFACTS_$platform" "PASS" "Found $deb_files deb(s) and $appimage_files AppImage(s)"
                            found_artifacts=$((found_artifacts + 1))
                        else
                            log_verification "ARTIFACTS_$platform" "FAIL" "No deb or AppImage files found"
                        fi
                    else
                        log_verification "ARTIFACTS_$platform" "FAIL" "No Linux build artifacts found"
                    fi
                    ;;
                Windows)
                    # Check for Windows artifacts
                    if [ -d "$platform_dir/msi" ] || [ -d "$platform_dir/nsis" ]; then
                        local msi_files=$(find "$platform_dir" -name "*.msi" 2>/dev/null | wc -l)
                        local exe_files=$(find "$platform_dir" -name "*.exe" 2>/dev/null | wc -l)
                        
                        if [ "$msi_files" -gt 0 ] || [ "$exe_files" -gt 0 ]; then
                            log_verification "ARTIFACTS_$platform" "PASS" "Found $msi_files MSI(s) and $exe_files exe(s)"
                            found_artifacts=$((found_artifacts + 1))
                        else
                            log_verification "ARTIFACTS_$platform" "FAIL" "No MSI or exe files found"
                        fi
                    else
                        log_verification "ARTIFACTS_$platform" "FAIL" "No Windows build artifacts found"
                    fi
                    ;;
                macOS-*)
                    # Check for macOS artifacts
                    if [ -d "$platform_dir/macos" ]; then
                        local app_files=$(find "$platform_dir" -name "*.app" 2>/dev/null | wc -l)
                        local dmg_files=$(find "$platform_dir" -name "*.dmg" 2>/dev/null | wc -l)
                        
                        if [ "$app_files" -gt 0 ] || [ "$dmg_files" -gt 0 ]; then
                            log_verification "ARTIFACTS_$platform" "PASS" "Found $app_files app(s) and $dmg_files dmg(s)"
                            found_artifacts=$((found_artifacts + 1))
                        else
                            log_verification "ARTIFACTS_$platform" "FAIL" "No app or dmg files found"
                        fi
                    else
                        log_verification "ARTIFACTS_$platform" "FAIL" "No macOS build artifacts found"
                    fi
                    ;;
            esac
        else
            log_verification "ARTIFACTS_$platform" "SKIP" "Platform directory not found"
        fi
    done
    
    if [ "$found_artifacts" -gt 0 ]; then
        log_verification "ARTIFACTS_OVERALL" "PASS" "Found artifacts for $found_artifacts platform(s)"
        return 0
    else
        log_verification "ARTIFACTS_OVERALL" "FAIL" "No build artifacts found"
        return 1
    fi
}

# Function to verify file sizes and integrity
verify_file_integrity() {
    echo
    echo "=== Verifying File Integrity ==="
    
    local total_files=0
    local verified_files=0
    
    if [ ! -d "$BUILD_DIR" ]; then
        log_verification "FILE_INTEGRITY" "FAIL" "Build directory does not exist"
        return 1
    fi
    
    # Find all build artifacts
    while IFS= read -r -d '' file; do
        total_files=$((total_files + 1))
        
        local filename=$(basename "$file")
        local filesize=$(stat -c%s "$file" 2>/dev/null || stat -f%z "$file" 2>/dev/null || echo "0")
        
        # Check file size (should be > 1MB for application bundles)
        if [ "$filesize" -gt 1048576 ]; then
            log_verification "FILE_SIZE_$filename" "PASS" "Size: $(numfmt --to=iec "$filesize")"
            verified_files=$((verified_files + 1))
        else
            log_verification "FILE_SIZE_$filename" "WARN" "Small file size: $(numfmt --to=iec "$filesize")"
        fi
        
        # Verify file is not corrupted (basic check)
        if file "$file" | grep -q "data\|executable\|archive"; then
            log_verification "FILE_TYPE_$filename" "PASS" "Valid file type"
        else
            log_verification "FILE_TYPE_$filename" "WARN" "Unusual file type: $(file "$file" | cut -d: -f2-)"
        fi
        
    done < <(find "$BUILD_DIR" -type f \( -name "*.deb" -o -name "*.AppImage" -o -name "*.msi" -o -name "*.exe" -o -name "*.app" -o -name "*.dmg" \) -print0 2>/dev/null)
    
    if [ "$total_files" -gt 0 ]; then
        log_verification "FILE_INTEGRITY_OVERALL" "PASS" "Verified $verified_files/$total_files files"
        return 0
    else
        log_verification "FILE_INTEGRITY_OVERALL" "FAIL" "No build artifacts found to verify"
        return 1
    fi
}

# Function to verify metadata and configuration
verify_metadata() {
    echo
    echo "=== Verifying Metadata and Configuration ==="
    
    # Check package.json version
    if [ -f "package.json" ]; then
        local package_version=$(node -p "require('./package.json').version" 2>/dev/null || echo "unknown")
        log_verification "PACKAGE_VERSION" "PASS" "Package version: $package_version"
    else
        log_verification "PACKAGE_VERSION" "FAIL" "package.json not found"
    fi
    
    # Check Cargo.toml version
    if [ -f "src-tauri/Cargo.toml" ]; then
        local cargo_version=$(grep -E '^version\s*=' src-tauri/Cargo.toml | cut -d'"' -f2 || echo "unknown")
        log_verification "CARGO_VERSION" "PASS" "Cargo version: $cargo_version"
    else
        log_verification "CARGO_VERSION" "FAIL" "src-tauri/Cargo.toml not found"
    fi
    
    # Check tauri.conf.json
    if [ -f "src-tauri/tauri.conf.json" ]; then
        local tauri_version=$(node -p "require('./src-tauri/tauri.conf.json').version" 2>/dev/null || echo "unknown")
        local product_name=$(node -p "require('./src-tauri/tauri.conf.json').productName" 2>/dev/null || echo "unknown")
        log_verification "TAURI_CONFIG" "PASS" "Product: $product_name, Version: $tauri_version"
    else
        log_verification "TAURI_CONFIG" "FAIL" "src-tauri/tauri.conf.json not found"
    fi
    
    # Verify version consistency
    if [ -f "package.json" ] && [ -f "src-tauri/Cargo.toml" ] && [ -f "src-tauri/tauri.conf.json" ]; then
        local pkg_ver=$(node -p "require('./package.json').version" 2>/dev/null)
        local cargo_ver=$(grep -E '^version\s*=' src-tauri/Cargo.toml | cut -d'"' -f2)
        local tauri_ver=$(node -p "require('./src-tauri/tauri.conf.json').version" 2>/dev/null)
        
        if [ "$pkg_ver" = "$cargo_ver" ] && [ "$cargo_ver" = "$tauri_ver" ]; then
            log_verification "VERSION_CONSISTENCY" "PASS" "All versions match: $pkg_ver"
        else
            log_verification "VERSION_CONSISTENCY" "FAIL" "Version mismatch - package.json: $pkg_ver, Cargo.toml: $cargo_ver, tauri.conf.json: $tauri_ver"
        fi
    fi
}

# Function to run basic smoke tests
run_smoke_tests() {
    echo
    echo "=== Running Smoke Tests ==="
    
    # Test frontend build
    if [ -d "dist" ]; then
        local dist_files=$(find dist -type f | wc -l)
        if [ "$dist_files" -gt 0 ]; then
            log_verification "FRONTEND_BUILD" "PASS" "Frontend built with $dist_files files"
        else
            log_verification "FRONTEND_BUILD" "FAIL" "Frontend dist directory is empty"
        fi
    else
        log_verification "FRONTEND_BUILD" "FAIL" "Frontend dist directory not found"
    fi
    
    # Test TypeScript compilation
    if npm run check >/dev/null 2>&1; then
        log_verification "TYPESCRIPT_CHECK" "PASS" "TypeScript compilation successful"
    else
        log_verification "TYPESCRIPT_CHECK" "FAIL" "TypeScript compilation failed"
    fi
    
    # Test Rust compilation (check only, no full build)
    cd src-tauri
    if cargo check >/dev/null 2>&1; then
        log_verification "RUST_CHECK" "PASS" "Rust compilation check successful"
    else
        log_verification "RUST_CHECK" "FAIL" "Rust compilation check failed"
    fi
    cd ..
}

# Function to create verification report
create_verification_report() {
    echo
    echo "=== Creating Verification Report ==="
    
    local report_file="$VERIFY_DIR/verification-report.md"
    
    cat > "$report_file" << EOF
# Prescription Build Verification Report

Generated: $(date -u +"%Y-%m-%d %H:%M:%S UTC")
Platform: $CURRENT_PLATFORM ($(uname -m))

## Build Environment
- Node.js: $(node --version 2>/dev/null || echo "Not available")
- npm: $(npm --version 2>/dev/null || echo "Not available")
- Rust: $(rustc --version 2>/dev/null || echo "Not available")
- Cargo: $(cargo --version 2>/dev/null || echo "Not available")

## Project Information
EOF
    
    if [ -f "package.json" ]; then
        echo "- Package Version: $(node -p "require('./package.json').version" 2>/dev/null || echo "unknown")" >> "$report_file"
        echo "- Package Name: $(node -p "require('./package.json').name" 2>/dev/null || echo "unknown")" >> "$report_file"
    fi
    
    echo >> "$report_file"
    echo "## Verification Results Summary" >> "$report_file"
    echo >> "$report_file"
    
    # Parse verification results
    if [ -f "$VERIFY_DIR/verification-results.log" ]; then
        local total_tests=$(grep -c ":" "$VERIFY_DIR/verification-results.log" || echo "0")
        local passed_tests=$(grep -c "PASS" "$VERIFY_DIR/verification-results.log" || echo "0")
        local failed_tests=$(grep -c "FAIL" "$VERIFY_DIR/verification-results.log" || echo "0")
        local warning_tests=$(grep -c "WARN" "$VERIFY_DIR/verification-results.log" || echo "0")
        local skipped_tests=$(grep -c "SKIP" "$VERIFY_DIR/verification-results.log" || echo "0")
        
        echo "- Total Verifications: $total_tests" >> "$report_file"
        echo "- Passed: $passed_tests" >> "$report_file"
        echo "- Failed: $failed_tests" >> "$report_file"
        echo "- Warnings: $warning_tests" >> "$report_file"
        echo "- Skipped: $skipped_tests" >> "$report_file"
        echo >> "$report_file"
        
        echo "## Build Artifacts" >> "$report_file"
        echo >> "$report_file"
        
        if [ -d "$BUILD_DIR" ]; then
            echo "Build directory structure:" >> "$report_file"
            echo '```' >> "$report_file"
            find "$BUILD_DIR" -type f | sort | sed 's/^/  /' >> "$report_file"
            echo '```' >> "$report_file"
            echo >> "$report_file"
        fi
        
        echo "## Detailed Results" >> "$report_file"
        echo >> "$report_file"
        while IFS= read -r line; do
            echo "- $line" >> "$report_file"
        done < "$VERIFY_DIR/verification-results.log"
    fi
    
    echo "Verification report generated: $report_file"
}

# Function to show usage
show_usage() {
    echo "Usage: $0 [OPTIONS] [CHECKS...]"
    echo
    echo "Options:"
    echo "  -h, --help        Show this help message"
    echo "  -v, --verbose     Enable verbose output"
    echo "  --report-only     Generate report from existing results"
    echo
    echo "Checks:"
    echo "  artifacts         Verify build artifacts exist and are valid"
    echo "  integrity         Check file sizes and basic integrity"
    echo "  metadata          Verify version consistency and configuration"
    echo "  smoke             Run basic smoke tests"
    echo "  all               Run all verification checks"
    echo
    echo "Examples:"
    echo "  $0 artifacts integrity    # Check artifacts and integrity"
    echo "  $0 all                    # Run all verifications"
    echo "  $0 --report-only          # Generate report from existing results"
}

# Parse command line arguments
VERBOSE=false
REPORT_ONLY=false
CHECKS=()

while [[ $# -gt 0 ]]; do
    case $1 in
        -h|--help)
            show_usage
            exit 0
            ;;
        -v|--verbose)
            VERBOSE=true
            shift
            ;;
        --report-only)
            REPORT_ONLY=true
            shift
            ;;
        artifacts|integrity|metadata|smoke|all)
            CHECKS+=("$1")
            shift
            ;;
        *)
            echo "Unknown option: $1"
            show_usage
            exit 1
            ;;
    esac
done

# Enable verbose output if requested
if [ "$VERBOSE" = true ]; then
    set -x
fi

# Generate report only if requested
if [ "$REPORT_ONLY" = true ]; then
    create_verification_report
    exit 0
fi

# Default to all checks if none specified
if [ ${#CHECKS[@]} -eq 0 ]; then
    CHECKS=("all")
fi

# Initialize verification results log
echo "=== Prescription Build Verification Results ===" > "$VERIFY_DIR/verification-results.log"
echo "Started: $(date -u +"%Y-%m-%d %H:%M:%S UTC")" >> "$VERIFY_DIR/verification-results.log"
echo >> "$VERIFY_DIR/verification-results.log"

# Run verification checks
SUCCESS_COUNT=0
TOTAL_COUNT=0

for check in "${CHECKS[@]}"; do
    case "$check" in
        artifacts)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if verify_build_artifacts; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        integrity)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if verify_file_integrity; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        metadata)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if verify_metadata; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        smoke)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if run_smoke_tests; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        all)
            # Run all checks
            for subcheck in artifacts integrity metadata smoke; do
                TOTAL_COUNT=$((TOTAL_COUNT + 1))
                case "$subcheck" in
                    artifacts)
                        if verify_build_artifacts; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                    integrity)
                        if verify_file_integrity; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                    metadata)
                        if verify_metadata; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                    smoke)
                        if run_smoke_tests; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                esac
            done
            ;;
        *)
            echo "❌ Unknown check: $check"
            ;;
    esac
done

# Create verification report
create_verification_report

# Summary
echo
echo "=== Verification Summary ==="
echo "Successful verifications: $SUCCESS_COUNT/$TOTAL_COUNT"

if [ $SUCCESS_COUNT -eq $TOTAL_COUNT ]; then
    echo "🎉 All verifications passed!"
    exit 0
else
    echo "⚠ Some verifications failed"
    exit 1
fi