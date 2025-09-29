# Justfile for managing the res-ai microservices

# Default recipe - shows available commands
default:
    @just --list

# Install dependencies
install:
    cargo build
    @echo "Installing cargo-watch if not present..."
    @cargo install cargo-watch 2>/dev/null || echo "cargo-watch already installed"

# Run all services in parallel
dev:
    #!/usr/bin/env bash
    set -euo pipefail
    echo "Starting all services..."

    # Clean up any existing PID file
    rm -f /tmp/just-services.pids

    # Function to start a service in background
    start_service() {
        local name="$1"
        local cmd="$2"
        echo "🚀 Starting $name..."

        # Start the process and get its PID
        eval "$cmd" &
        local shell_pid=$!

        # Wait a moment for cargo watch to actually start
        sleep 2

        # Find the actual cargo watch process - it should be a child of our shell
        local cargo_pid=$(pgrep -P $shell_pid 2>/dev/null | head -1)

        if [ -n "$cargo_pid" ]; then
            echo "$name:$cargo_pid" >> /tmp/just-services.pids
            echo "Started $name with cargo watch PID $cargo_pid"
        else
            # Fallback: try to find by command pattern
            cargo_pid=$(pgrep -f "cargo watch.*$name" 2>/dev/null | tail -1)
            if [ -n "$cargo_pid" ]; then
                echo "$name:$cargo_pid" >> /tmp/just-services.pids
                echo "Started $name with found PID $cargo_pid"
            else
                echo "$name:$shell_pid" >> /tmp/just-services.pids
                echo "Started $name with shell PID $shell_pid (fallback)"
            fi
        fi
        sleep 0.5  # Small delay between starts
    }

    # Start all services
    start_service "tantra" "cargo watch -w tantra/src -w tantra.yaml -x 'run -p tantra'"
    start_service "anucha-prajna" "cargo watch -w anucha/src -w prajna.anucha.yaml -x 'run -p anucha prajna.anucha.yaml'"
    start_service "prajna" "cargo watch -w prajna/src -x 'run -p prajna'"
    start_service "anucha-smriti" "cargo watch -w anucha/src -w smriti.anucha.yaml -x 'run -p anucha smriti.anucha.yaml'"
    start_service "smriti" "cargo watch -w smriti/src -x 'run -p smriti'"
    start_service "anucha-kriya" "cargo watch -w anucha/src -w kriya.anucha.yaml -x 'run -p anucha kriya.anucha.yaml'"
    start_service "kriya" "cargo watch -w kriya/src -x 'run -p kriya'"

    echo ""
    echo "All services started! PIDs saved to /tmp/just-services.pids"
    echo "Use 'just stop' to stop all services or 'just ps' to see status"
    echo "Press Ctrl+C to stop this script (services will continue running)"

    # Wait for user interrupt
    trap 'echo "Script interrupted. Services are still running."; exit 0' INT
    while true; do sleep 1; done

# Individual service commands
tantra:
    @echo "🚀 Starting Tantra (API Gateway)..."
    cargo watch -w tantra/src -w tantra.yaml -x "run -p tantra"

anucha-prajna:
    @echo "🔧 Starting Anucha for Prajna..."
    cargo watch -w anucha/src -w prajna.anucha.yaml -x "run -p anucha prajna.anucha.yaml"

prajna:
    @echo "🧠 Starting Prajna (Orchestrator)..."
    cargo watch -w prajna/src -x "run -p prajna"

anucha-smriti:
    @echo "🔧 Starting Anucha for Smriti..."
    cargo watch -w anucha/src -w smriti.anucha.yaml -x "run -p anucha smriti.anucha.yaml"

smriti:
    @echo "💾 Starting Smriti (DB + Vector Service)..."
    cargo watch -w smriti/src -x "run -p smriti"

anucha-kriya:
    @echo "🔧 Starting Anucha for Kriya..."
    cargo watch -w anucha/src -w kriya.anucha.yaml -x "run -p anucha kriya.anucha.yaml"

kriya:
    @echo "⚡ Starting Kriya (Agent Execution Service)..."
    cargo watch -w kriya/src -x "run -p kriya"

clear-ports:
    @echo "Clearing common development ports..."
    @just kill-ports 3000 9319 6222 5331
    @echo "✅ Common development ports cleared"



# Stop all services (useful for cleanup)
stop:
    #!/usr/bin/env bash
    echo "Stopping all services..."

    # Function to stop a process by PID
    stop_process() {
        local pid="$1"
        local name="$2"

        if kill -0 "$pid" 2>/dev/null; then
            echo "Stopping $name (PID: $pid)..."

            # Kill the process and its children
            pkill -P "$pid" 2>/dev/null || true  # Kill children first
            kill -TERM "$pid" 2>/dev/null || true  # Then kill the parent

            # Wait up to 5 seconds for graceful shutdown
            for i in {1..5}; do
                if ! kill -0 "$pid" 2>/dev/null; then
                    echo "✅ $name stopped gracefully"
                    return 0
                fi
                sleep 1
            done

            # Force kill if still running
            if kill -0 "$pid" 2>/dev/null; then
                echo "Force killing $name and its children (PID: $pid)..."
                pkill -KILL -P "$pid" 2>/dev/null || true  # Force kill children
                kill -KILL "$pid" 2>/dev/null || true      # Force kill parent
                sleep 1

                if kill -0 "$pid" 2>/dev/null; then
                    echo "⚠️  Failed to stop $name (PID: $pid)"
                else
                    echo "✅ $name force-stopped"
                fi
            fi
        else
            echo "⚠️  $name was not running (PID: $pid)"
        fi
    }

    # Stop services from single PID file
    stopped_any=false
    if [ -f /tmp/just-services.pids ]; then
        while IFS=':' read -r name pid; do
            if [ -n "$name" ] && [ -n "$pid" ] && [[ "$pid" =~ ^[0-9]+$ ]]; then
                stop_process "$pid" "$name"
                stopped_any=true
            fi
        done < /tmp/just-services.pids

        # Remove the PID file
        rm -f /tmp/just-services.pids
    fi

    # Final cleanup - kill any remaining processes by pattern
    echo "Final cleanup of remaining cargo processes..."

    # Kill any remaining cargo watch processes for our services
    pkill -f "cargo watch.*tantra" 2>/dev/null || true
    pkill -f "cargo watch.*anucha.*prajna" 2>/dev/null || true
    pkill -f "cargo watch.*prajna" 2>/dev/null || true
    pkill -f "cargo watch.*anucha.*smriti" 2>/dev/null || true
    pkill -f "cargo watch.*smriti" 2>/dev/null || true
    pkill -f "cargo watch.*anucha.*kriya" 2>/dev/null || true
    pkill -f "cargo watch.*kriya" 2>/dev/null || true

    # Kill any cargo run processes for our services
    pkill -f "cargo run.*tantra" 2>/dev/null || true
    pkill -f "cargo run.*anucha" 2>/dev/null || true
    pkill -f "cargo run.*prajna" 2>/dev/null || true
    pkill -f "cargo run.*smriti" 2>/dev/null || true
    pkill -f "cargo run.*kriya" 2>/dev/null || true

    # More aggressive cleanup - kill by port if processes are still running
    echo "Checking and cleaning up ports..."
    lsof -ti:3000 2>/dev/null | xargs -r kill -KILL 2>/dev/null || true
    lsof -ti:8080 2>/dev/null | xargs -r kill -KILL 2>/dev/null || true
    lsof -ti:8081 2>/dev/null | xargs -r kill -KILL 2>/dev/null || true
    lsof -ti:8082 2>/dev/null | xargs -r kill -KILL 2>/dev/null || true
    lsof -ti:8083 2>/dev/null | xargs -r kill -KILL 2>/dev/null || true
    lsof -ti:8084 2>/dev/null | xargs -r kill -KILL 2>/dev/null || true
    lsof -ti:8085 2>/dev/null | xargs -r kill -KILL 2>/dev/null || true

    sleep 1

    if [ "$stopped_any" = false ]; then
        echo "No services were running via 'just dev'"
    fi

    echo "✅ All services stopped and cleaned up"

# Clean and rebuild
clean:
    cargo clean
    cargo build

# Run in release mode
release:
    #!/usr/bin/env bash
    set -euo pipefail
    echo "Starting all services in release mode..."

    # Function to start a service in background
    start_service() {
        local name="$1"
        local cmd="$2"
        echo "🚀 Starting $name (Release)..."
        eval "$cmd" &
        local pid=$!
        echo "$name:$pid" >> /tmp/just-services.pids
        echo "Started $name with PID $pid"
        sleep 0.5
    }

    # Start all services in release mode
    start_service "tantra" "cargo watch -w tantra/src -w tantra.yaml -x 'run --release -p tantra'"
    start_service "anucha-prajna" "cargo watch -w anucha/src -w prajna.anucha.yaml -x 'run --release -p anucha prajna.anucha.yaml'"
    start_service "prajna" "cargo watch -w prajna/src -x 'run --release -p prajna'"
    start_service "anucha-smriti" "cargo watch -w anucha/src -w smriti.anucha.yaml -x 'run --release -p anucha smriti.anucha.yaml'"
    start_service "smriti" "cargo watch -w smriti/src -x 'run --release -p smriti'"
    start_service "anucha-kriya" "cargo watch -w anucha/src -w kriya.anucha.yaml -x 'run --release -p anucha kriya.anucha.yaml'"
    start_service "kriya" "cargo watch -w kriya/src -x 'run --release -p kriya'"

    echo ""
    echo "All services started in release mode! Use 'just stop' to stop them."
    echo "Press Ctrl+C to stop this script (services will continue running)"

    # Wait for user interrupt
    trap 'echo "Script interrupted. Services are still running."; exit 0' INT
    while true; do sleep 1; done

# Individual release service commands
tantra-release:
    @echo "🚀 Starting Tantra (Release)..."
    cargo watch -w tantra/src -w tantra.yaml -x "run --release -p tantra"

anucha-prajna-release:
    @echo "🔧 Starting Anucha for Prajna (Release)..."
    cargo watch -w anucha/src -w prajna.anucha.yaml -x "run --release -p anucha prajna.anucha.yaml"

prajna-release:
    @echo "🧠 Starting Prajna (Release)..."
    cargo watch -w prajna/src -x "run --release -p prajna"

anucha-smriti-release:
    @echo "🔧 Starting Anucha for Smriti (Release)..."
    cargo watch -w anucha/src -w smriti.anucha.yaml -x "run --release -p anucha smriti.anucha.yaml"

smriti-release:
    @echo "💾 Starting Smriti (Release)..."
    cargo watch -w smriti/src -x "run --release -p smriti"

anucha-kriya-release:
    @echo "🔧 Starting Anucha for Kriya (Release)..."
    cargo watch -w anucha/src -w kriya.anucha.yaml -x "run --release -p anucha kriya.anucha.yaml"

kriya-release:
    @echo "⚡ Starting Kriya (Release)..."
    cargo watch -w kriya/src -x "run --release -p kriya"

# Development helpers
test:
    cargo test --workspace

check:
    cargo check --workspace

fmt:
    cargo fmt --all

clippy:
    cargo clippy --workspace -- -D warnings

# Show service status
ps:
    #!/usr/bin/env bash
    echo "=== Service Status ==="

    # Check services from single PID file
    found_services=false
    if [ -f /tmp/just-services.pids ]; then
        while IFS=':' read -r name pid; do
            if [ -n "$name" ] && [ -n "$pid" ] && [[ "$pid" =~ ^[0-9]+$ ]]; then
                if kill -0 "$pid" 2>/dev/null; then
                    echo "✅ $name (PID: $pid) - Running"
                    found_services=true
                else
                    echo "❌ $name (PID: $pid) - Stopped"
                fi
            fi
        done < /tmp/just-services.pids
    fi

    if [ "$found_services" = false ]; then
        echo "No services running via 'just dev'"
    fi

    echo ""
    echo "=== All Cargo Watch Processes ==="
    ps aux | grep -E "(cargo watch|cargo run)" | grep -v grep || echo "No cargo processes running"

# Health check - verify all config files exist
health:
    @echo "🔍 Checking configuration files..."
    @test -f tantra.yaml && echo "✅ tantra.yaml exists" || echo "❌ tantra.yaml missing"
    @test -f prajna.anucha.yaml && echo "✅ prajna.anucha.yaml exists" || echo "❌ prajna.anucha.yaml missing"
    @test -f smriti.anucha.yaml && echo "✅ smriti.anucha.yaml exists" || echo "❌ smriti.anucha.yaml missing"
    @test -f kriya.anucha.yaml && echo "✅ kriya.anucha.yaml exists" || echo "❌ kriya.anucha.yaml missing"
    @echo "🔍 Checking source directories..."
    @test -d tantra/src && echo "✅ tantra/src exists" || echo "❌ tantra/src missing"
    @test -d anucha/src && echo "✅ anucha/src exists" || echo "❌ anucha/src missing"
    @test -d prajna/src && echo "✅ prajna/src exists" || echo "❌ prajna/src missing"
    @test -d smriti/src && echo "✅ smriti/src exists" || echo "❌ smriti/src missing"
    @test -d kriya/src && echo "✅ kriya/src exists" || echo "❌ kriya/src missing"

# Quick restart - stop and start dev
restart: stop
    @sleep 2
    @just dev

# Logs - show running processes and basic log info
logs:
    @echo "=== Current Service Status ==="
    @just ps
    @echo ""
    @echo "=== Process Tree ==="
    @if [ -f /tmp/just-services.pids ]; then pstree -p $$(cat /tmp/just-services.pids | cut -d: -f2 | tr '\n' ' ') 2>/dev/null || echo "No managed processes found"; else echo "No PID file found"; fi
    @echo ""
    @echo "Note: For detailed logs, check individual service output or add file logging to your services."

# Clean up temporary files
clean-tmp:
    @echo "Cleaning up temporary files..."
    @rm -f /tmp/just-*.pid /tmp/just-services.pids
    @rm -f /tmp/run_*.sh
    @echo "✅ Temporary files cleaned"



# Kill process by port number
kill-port port:
    #!/usr/bin/env bash
    echo "Killing process on port {{port}}..."
    if command -v lsof >/dev/null 2>&1; then
        pids=$(lsof -ti:{{port}} 2>/dev/null || echo "")
        if [ -n "$pids" ]; then
            echo "Found processes: $pids"
            echo "$pids" | xargs kill -TERM 2>/dev/null || true
            sleep 2
            # Force kill if still running
            remaining=$(lsof -ti:{{port}} 2>/dev/null || echo "")
            if [ -n "$remaining" ]; then
                echo "Force killing remaining processes: $remaining"
                echo "$remaining" | xargs kill -KILL 2>/dev/null || true
            fi
            echo "✅ Port {{port}} cleared"
        else
            echo "No process found on port {{port}}"
        fi
    else
        echo "lsof command not found. Install it with: brew install lsof"
    fi

# Kill processes on multiple ports
kill-ports *ports:
    #!/usr/bin/env bash
    for port in {{ports}}; do
        echo "Killing process on port $port..."
        if command -v lsof >/dev/null 2>&1; then
            pids=$(lsof -ti:$port 2>/dev/null || echo "")
            if [ -n "$pids" ]; then
                echo "Found processes on port $port: $pids"
                echo "$pids" | xargs kill -TERM 2>/dev/null || true
            else
                echo "No process found on port $port"
            fi
        fi
    done

    # Wait a bit and force kill any remaining
    sleep 2
    for port in {{ports}}; do
        if command -v lsof >/dev/null 2>&1; then
            remaining=$(lsof -ti:$port 2>/dev/null || echo "")
            if [ -n "$remaining" ]; then
                echo "Force killing remaining processes on port $port: $remaining"
                echo "$remaining" | xargs kill -KILL 2>/dev/null || true
            fi
        fi
    done
    echo "✅ All specified ports cleared"

# Show what's running on specific port
port-info port:
    @echo "=== Port {{port}} Information ==="
    @lsof -i :{{port}} 2>/dev/null || echo "No process found on port {{port}}"

# Show all listening ports
ports:
    @echo "=== All Listening Ports ==="
    @lsof -i -P -n | grep LISTEN | sort -k9

# Kill common development ports
kill-dev-ports:
    @echo "Killing processes on common development ports..."
    @just kill-ports 3000 9319 6222 5331
