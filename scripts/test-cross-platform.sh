#!/bin/bash

# Cross-platform testing script for Prescription
# Tests compilation, UI features, and functionality across different targets

set -e

PROJECT_NAME="prescription"
TEST_DIR="test-results"
CURRENT_PLATFORM=$(uname -s | tr '[:upper:]' '[:lower:]')

echo "=== Prescription Cross-Platform Testing ==="
echo "Current platform: $CURRENT_PLATFORM"
echo "Test directory: $TEST_DIR"
echo

# Create test results directory
mkdir -p "$TEST_DIR"

# Function to log test results
log_result() {
    local test_name=$1
    local result=$2
    local message=$3
    local timestamp=$(date -u +"%Y-%m-%d %H:%M:%S UTC")
    
    echo "[$timestamp] $test_name: $result - $message" | tee -a "$TEST_DIR/test-results.log"
    
    if [ "$result" = "PASS" ]; then
        echo "✅ $test_name: $message"
    else
        echo "❌ $test_name: $message"
    fi
}

# Function to test Rust compilation for target
test_rust_compilation() {
    local target=$1
    local platform_name=$2
    
    echo
    echo "=== Testing Rust compilation for $platform_name ($target) ==="
    
    # Check if target is installed
    if ! rustup target list --installed | grep -q "^$target\$"; then
        log_result "RUST_TARGET_$platform_name" "SKIP" "Target $target not installed"
        return 1
    fi
    
    # Test compilation without full build
    cd src-tauri
    if cargo check --target "$target" --release 2>"../$TEST_DIR/rust-check-$platform_name.log"; then
        log_result "RUST_COMPILE_$platform_name" "PASS" "Rust code compiles for $target"
        cd ..
        return 0
    else
        log_result "RUST_COMPILE_$platform_name" "FAIL" "Rust compilation failed for $target"
        cd ..
        return 1
    fi
}

# Function to test frontend build
test_frontend_build() {
    echo
    echo "=== Testing frontend build ==="
    
    # Install dependencies if needed
    if [ ! -d "node_modules" ]; then
        echo "Installing npm dependencies..."
        npm install
    fi
    
    # Test TypeScript compilation
    if npm run check 2>"$TEST_DIR/typescript-check.log"; then
        log_result "TYPESCRIPT_CHECK" "PASS" "TypeScript compilation successful"
    else
        log_result "TYPESCRIPT_CHECK" "FAIL" "TypeScript compilation failed"
        return 1
    fi
    
    # Test frontend build
    if npm run build 2>"$TEST_DIR/frontend-build.log"; then
        log_result "FRONTEND_BUILD" "PASS" "Frontend build successful"
        return 0
    else
        log_result "FRONTEND_BUILD" "FAIL" "Frontend build failed"
        return 1
    fi
}

# Function to test database operations
test_database_operations() {
    echo
    echo "=== Testing database operations ==="
    
    cd src-tauri
    
    # Test database migrations and basic operations
    if cargo test --lib --test="" db:: 2>"../$TEST_DIR/database-test.log"; then
        log_result "DATABASE_OPS" "PASS" "Database operations test passed"
        cd ..
        return 0
    else
        log_result "DATABASE_OPS" "FAIL" "Database operations test failed"
        cd ..
        return 1
    fi
}

# Function to test vector operations
test_vector_operations() {
    echo
    echo "=== Testing vector operations ==="
    
    cd src-tauri
    
    # Test vector pipeline
    if cargo test --lib vector:: 2>"../$TEST_DIR/vector-test.log"; then
        log_result "VECTOR_OPS" "PASS" "Vector operations test passed"
        cd ..
        return 0
    else
        log_result "VECTOR_OPS" "FAIL" "Vector operations test failed"
        cd ..
        return 1
    fi
}

# Function to test AI integration
test_ai_integration() {
    echo
    echo "=== Testing AI integration ==="
    
    cd src-tauri
    
    # Test AI service integration (without requiring running Ollama)
    if cargo test --lib ai:: 2>"../$TEST_DIR/ai-test.log"; then
        log_result "AI_INTEGRATION" "PASS" "AI integration test passed"
        cd ..
        return 0
    else
        log_result "AI_INTEGRATION" "FAIL" "AI integration test failed"
        cd ..
        return 1
    fi
}

# Function to test file path handling
test_file_path_handling() {
    echo
    echo "=== Testing cross-platform file path handling ==="
    
    cd src-tauri
    
    # Test storage operations that handle file paths
    if cargo test --lib storage:: 2>"../$TEST_DIR/filepath-test.log"; then
        log_result "FILE_PATH_HANDLING" "PASS" "File path handling test passed"
        cd ..
        return 0
    else
        log_result "FILE_PATH_HANDLING" "FAIL" "File path handling test failed"
        cd ..
        return 1
    fi
}

# Function to generate compatibility report
generate_compatibility_report() {
    echo
    echo "=== Generating Compatibility Report ==="
    
    local report_file="$TEST_DIR/compatibility-report.md"
    
    cat > "$report_file" << EOF
# Prescription Cross-Platform Compatibility Report

Generated: $(date -u +"%Y-%m-%d %H:%M:%S UTC")
Platform: $CURRENT_PLATFORM ($(uname -m))

## Test Environment
- Node.js: $(node --version)
- npm: $(npm --version)
- Rust: $(rustc --version)
- Cargo: $(cargo --version)

## Installed Rust Targets
$(rustup target list --installed | sed 's/^/- /')

## Test Results Summary

EOF
    
    # Parse test results
    local total_tests=0
    local passed_tests=0
    local failed_tests=0
    local skipped_tests=0
    
    if [ -f "$TEST_DIR/test-results.log" ]; then
        total_tests=$(grep -c ":" "$TEST_DIR/test-results.log" || echo "0")
        passed_tests=$(grep -c "PASS" "$TEST_DIR/test-results.log" || echo "0")
        failed_tests=$(grep -c "FAIL" "$TEST_DIR/test-results.log" || echo "0")
        skipped_tests=$(grep -c "SKIP" "$TEST_DIR/test-results.log" || echo "0")
        
        echo "- Total Tests: $total_tests" >> "$report_file"
        echo "- Passed: $passed_tests" >> "$report_file"
        echo "- Failed: $failed_tests" >> "$report_file"
        echo "- Skipped: $skipped_tests" >> "$report_file"
        echo >> "$report_file"
        
        echo "## Detailed Results" >> "$report_file"
        echo >> "$report_file"
        while IFS= read -r line; do
            echo "- $line" >> "$report_file"
        done < "$TEST_DIR/test-results.log"
    fi
    
    echo "Compatibility report generated: $report_file"
}

# Function to show usage
show_usage() {
    echo "Usage: $0 [OPTIONS] [TESTS...]"
    echo
    echo "Options:"
    echo "  -h, --help        Show this help message"
    echo "  -v, --verbose     Enable verbose output"
    echo "  --report-only     Generate report from existing test results"
    echo
    echo "Tests:"
    echo "  frontend          Test frontend build and TypeScript"
    echo "  database          Test database operations"
    echo "  vector            Test vector operations"
    echo "  ai                Test AI integration"
    echo "  filepath          Test file path handling"
    echo "  rust-linux        Test Rust compilation for Linux"
    echo "  rust-windows      Test Rust compilation for Windows"
    echo "  rust-macos        Test Rust compilation for macOS"
    echo "  rust-macos-arm    Test Rust compilation for macOS ARM"
    echo "  all               Run all available tests"
    echo
    echo "Examples:"
    echo "  $0 frontend database          # Test frontend and database"
    echo "  $0 all                        # Run all tests"
    echo "  $0 --report-only              # Generate report from existing results"
}

# Parse command line arguments
VERBOSE=false
REPORT_ONLY=false
TESTS=()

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
        frontend|database|vector|ai|filepath|rust-linux|rust-windows|rust-macos|rust-macos-arm|all)
            TESTS+=("$1")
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
    generate_compatibility_report
    exit 0
fi

# Default to all tests if none specified
if [ ${#TESTS[@]} -eq 0 ]; then
    TESTS=("all")
fi

# Initialize test results log
echo "=== Prescription Cross-Platform Test Results ===" > "$TEST_DIR/test-results.log"
echo "Started: $(date -u +"%Y-%m-%d %H:%M:%S UTC")" >> "$TEST_DIR/test-results.log"
echo >> "$TEST_DIR/test-results.log"

# Check prerequisites
echo "Checking prerequisites..."

# Check Node.js and npm
if ! command -v node &> /dev/null; then
    log_result "PREREQUISITES" "FAIL" "Node.js is not installed"
    exit 1
fi

if ! command -v npm &> /dev/null; then
    log_result "PREREQUISITES" "FAIL" "npm is not installed"
    exit 1
fi

# Check Rust and Cargo
if ! command -v rustc &> /dev/null; then
    log_result "PREREQUISITES" "FAIL" "Rust is not installed"
    exit 1
fi

if ! command -v cargo &> /dev/null; then
    log_result "PREREQUISITES" "FAIL" "Cargo is not installed"
    exit 1
fi

log_result "PREREQUISITES" "PASS" "All prerequisites satisfied"

# Run tests
SUCCESS_COUNT=0
TOTAL_COUNT=0

for test in "${TESTS[@]}"; do
    case "$test" in
        frontend)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if test_frontend_build; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        database)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if test_database_operations; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        vector)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if test_vector_operations; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        ai)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if test_ai_integration; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        filepath)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if test_file_path_handling; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        rust-linux)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if test_rust_compilation "x86_64-unknown-linux-gnu" "Linux"; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        rust-windows)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if test_rust_compilation "x86_64-pc-windows-msvc" "Windows"; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        rust-macos)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if test_rust_compilation "x86_64-apple-darwin" "macOS-Intel"; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        rust-macos-arm)
            TOTAL_COUNT=$((TOTAL_COUNT + 1))
            if test_rust_compilation "aarch64-apple-darwin" "macOS-ARM"; then
                SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
            fi
            ;;
        all)
            # Run all tests
            for subtest in frontend database vector ai filepath rust-linux rust-windows rust-macos rust-macos-arm; do
                TOTAL_COUNT=$((TOTAL_COUNT + 1))
                case "$subtest" in
                    frontend)
                        if test_frontend_build; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                    database)
                        if test_database_operations; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                    vector)
                        if test_vector_operations; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                    ai)
                        if test_ai_integration; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                    filepath)
                        if test_file_path_handling; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                    rust-linux)
                        if test_rust_compilation "x86_64-unknown-linux-gnu" "Linux"; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                    rust-windows)
                        if test_rust_compilation "x86_64-pc-windows-msvc" "Windows"; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                    rust-macos)
                        if test_rust_compilation "x86_64-apple-darwin" "macOS-Intel"; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                    rust-macos-arm)
                        if test_rust_compilation "aarch64-apple-darwin" "macOS-ARM"; then
                            SUCCESS_COUNT=$((SUCCESS_COUNT + 1))
                        fi
                        ;;
                esac
            done
            ;;
        *)
            echo "❌ Unknown test: $test"
            ;;
    esac
done

# Generate compatibility report
generate_compatibility_report

# Summary
echo
echo "=== Test Summary ==="
echo "Successful tests: $SUCCESS_COUNT/$TOTAL_COUNT"

if [ $SUCCESS_COUNT -eq $TOTAL_COUNT ]; then
    echo "🎉 All tests passed!"
    exit 0
else
    echo "⚠ Some tests failed"
    exit 1
fi