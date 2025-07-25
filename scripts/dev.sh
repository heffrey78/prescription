#!/bin/bash

# Development environment startup script for Prescription
# Provides optimized hot reload development experience

set -e

PROJECT_NAME="prescription"
VITE_PORT=5173
HMR_PORT=5174

echo "=== Prescription Development Environment ==="
echo "Starting optimized development server..."
echo

# Function to check if port is available
check_port() {
    local port=$1
    if lsof -Pi :$port -sTCP:LISTEN -t >/dev/null 2>&1; then
        echo "⚠ Port $port is already in use"
        return 1
    else
        echo "✓ Port $port is available"
        return 0
    fi
}

# Function to kill process on port
kill_port() {
    local port=$1
    local pid=$(lsof -ti:$port)
    if [ ! -z "$pid" ]; then
        echo "Killing process on port $port (PID: $pid)"
        kill -9 $pid
        sleep 1
    fi
}

# Check prerequisites
echo "Checking prerequisites..."

if ! command -v node &> /dev/null; then
    echo "❌ Node.js is not installed"
    exit 1
fi

if ! command -v npm &> /dev/null; then
    echo "❌ npm is not installed"
    exit 1
fi

if ! command -v cargo &> /dev/null; then
    echo "❌ Rust/Cargo is not installed"
    exit 1
fi

echo "✅ Prerequisites satisfied"
echo

# Parse command line arguments
CLEAN=false
VERBOSE=false
KILL_PORTS=false

while [[ $# -gt 0 ]]; do
    case $1 in
        -c|--clean)
            CLEAN=true
            shift
            ;;
        -v|--verbose)
            VERBOSE=true
            shift
            ;;
        -k|--kill-ports)
            KILL_PORTS=true
            shift
            ;;
        -h|--help)
            echo "Usage: $0 [OPTIONS]"
            echo
            echo "Options:"
            echo "  -c, --clean      Clean node_modules and reinstall"
            echo "  -v, --verbose    Enable verbose output"
            echo "  -k, --kill-ports Kill processes on development ports"
            echo "  -h, --help       Show this help message"
            echo
            echo "Development servers:"
            echo "  Frontend: http://localhost:$VITE_PORT"
            echo "  HMR:      ws://localhost:$HMR_PORT"
            exit 0
            ;;
        *)
            echo "Unknown option: $1"
            echo "Use -h or --help for usage information"
            exit 1
            ;;
    esac
done

# Enable verbose output if requested
if [ "$VERBOSE" = true ]; then
    set -x
fi

# Kill ports if requested
if [ "$KILL_PORTS" = true ]; then
    echo "🔄 Killing processes on development ports..."
    kill_port $VITE_PORT
    kill_port $HMR_PORT
    echo
fi

# Check port availability
echo "Checking port availability..."
check_port $VITE_PORT
check_port $HMR_PORT
echo

# Clean installation if requested
if [ "$CLEAN" = true ]; then
    echo "🧹 Cleaning installation..."
    rm -rf node_modules package-lock.json
    echo "✓ Cleaned node_modules and package-lock.json"
    echo
fi

# Install dependencies
echo "📦 Installing/updating dependencies..."
npm install
echo "✅ Dependencies ready"
echo

# Sync versions
echo "🔄 Syncing versions..."
npm run version:sync
echo

# Check TypeScript
echo "🔍 Checking TypeScript..."
npm run check
if [ $? -ne 0 ]; then
    echo "⚠ TypeScript check failed, but continuing..."
fi
echo

# Start development environment
echo "🚀 Starting development environment..."
echo "Frontend will be available at: http://localhost:$VITE_PORT"
echo "Hot Module Replacement on port: $HMR_PORT"
echo
echo "Press Ctrl+C to stop all services"
echo "----------------------------------------"

# Start Tauri development server
# This will automatically start the Vite dev server via beforeDevCommand
exec npm run tauri:dev