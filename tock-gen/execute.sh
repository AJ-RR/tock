#!/bin/bash

# TOD Code Generator: Verification Script
# Generates drivers and verifies semantic equivalence

set -e  # Exit on error

echo "╔═══════════════════════════════════════════════════════════════════════════╗"
echo "║                    TOD Code Generator Verification                        ║"
echo "╚═══════════════════════════════════════════════════════════════════════════╝"
echo ""

# Generate drivers
echo "► Generating drivers from YAML..."
cd /Users/nanda/Documents/Nanda/Projects/rust/tock-all/tock-gen
./target/release/tock-gen examples/esp32c3_temperature.yaml -o generated_esp32c3_temperature.rs
./target/release/tock-gen examples/nrf5x_temperature.yaml -o generated_nrf5x_temperature.rs
echo "✅ Drivers generated"
echo ""

# Backup original handwritten files
echo "► Backing up original drivers..."
cp /Users/nanda/Documents/Nanda/Projects/rust/tock-all/tock/chips/esp32-c3/src/temperature.rs /tmp/esp32c3_temp_backup.rs
cp /Users/nanda/Documents/Nanda/Projects/rust/tock-all/tock/chips/nrf5x/src/temperature.rs /tmp/nrf5x_temp_backup.rs
echo "✅ Backups created"
echo ""

# ============================================================================
# ESP32-C3 Verification
# ============================================================================
echo "┌───────────────────────────────────────────────────────────────────────────┐"
echo "│  ESP32-C3 Temperature Driver Verification                                │"
echo "└───────────────────────────────────────────────────────────────────────────┘"
echo ""

# 1. Build with ORIGINAL handwritten code and get hash
echo "► Building with ORIGINAL ESP32-C3 driver..."
cd /Users/nanda/Documents/Nanda/Projects/rust/tock-all/tock/boards/esp32-c3-devkitM-1
cargo clean -p esp32-c3 > /dev/null 2>&1
ESP32_ORIG_HASH=$(make 2>&1 | grep -E "^[a-f0-9]{64}" | awk '{print $1}')
echo "  Original hash: $ESP32_ORIG_HASH"
echo ""

# 2. Clean cache
echo "► Cleaning build cache..."
cargo clean -p esp32-c3 > /dev/null 2>&1
echo ""

# 3. Replace with GENERATED code and get hash
echo "► Replacing with GENERATED ESP32-C3 driver..."
cd /Users/nanda/Documents/Nanda/Projects/rust/tock-all/tock/chips/esp32-c3/src
cp /Users/nanda/Documents/Nanda/Projects/rust/tock-all/tock-gen/generated_esp32c3_temperature.rs temperature.rs

cd /Users/nanda/Documents/Nanda/Projects/rust/tock-all/tock/boards/esp32-c3-devkitM-1
cargo clean -p esp32-c3 > /dev/null 2>&1
ESP32_GEN_HASH=$(make 2>&1 | grep -E "^[a-f0-9]{64}" | awk '{print $1}')
echo "  Generated hash: $ESP32_GEN_HASH"
echo ""

# 4. Compare ESP32-C3 hashes
echo "► Comparing ESP32-C3 hashes..."
if [ "$ESP32_ORIG_HASH" = "$ESP32_GEN_HASH" ]; then
    echo "  ✅ ESP32-C3: HASHES MATCH - Semantic equivalence verified!"
else
    echo "  ❌ ESP32-C3: HASHES DIFFER"
    echo "     Original:  $ESP32_ORIG_HASH"
    echo "     Generated: $ESP32_GEN_HASH"
fi
echo ""

# Restore ESP32-C3 original
echo "► Restoring original ESP32-C3 driver..."
cd /Users/nanda/Documents/Nanda/Projects/rust/tock-all/tock/chips/esp32-c3/src
mv /tmp/esp32c3_temp_backup.rs temperature.rs
echo "✅ ESP32-C3 original restored"
echo ""

# ============================================================================
# nRF5x Verification
# ============================================================================
echo "┌───────────────────────────────────────────────────────────────────────────┐"
echo "│  nRF52840 Temperature Driver Verification                                │"
echo "└───────────────────────────────────────────────────────────────────────────┘"
echo ""

# 1. Build with ORIGINAL code and get hash
echo "► Building with ORIGINAL nRF5x driver..."
cd /Users/nanda/Documents/Nanda/Projects/rust/tock-all/tock/boards/clue_nrf52840
cargo clean -p nrf5x > /dev/null 2>&1
NRF_ORIG_HASH=$(make 2>&1 | grep -E "^[a-f0-9]{64}" | awk '{print $1}')
echo "  Original hash: $NRF_ORIG_HASH"
echo ""

# 2. Clean cache
echo "► Cleaning build cache..."
cargo clean -p nrf5x > /dev/null 2>&1
echo ""

# 3. Replace with GENERATED code and get hash
echo "► Replacing with GENERATED nRF5x driver..."
cd /Users/nanda/Documents/Nanda/Projects/rust/tock-all/tock/chips/nrf5x/src
cp /Users/nanda/Documents/Nanda/Projects/rust/tock-all/tock-gen/generated_nrf5x_temperature.rs temperature.rs

cd /Users/nanda/Documents/Nanda/Projects/rust/tock-all/tock/boards/clue_nrf52840
cargo clean -p nrf5x > /dev/null 2>&1
NRF_GEN_HASH=$(make 2>&1 | grep -E "^[a-f0-9]{64}" | awk '{print $1}')
echo "  Generated hash: $NRF_GEN_HASH"
echo ""

# 4. Compare nRF5x hashes
echo "► Comparing nRF5x hashes..."
if [ "$NRF_ORIG_HASH" = "$NRF_GEN_HASH" ]; then
    echo "  ✅ nRF52840: HASHES MATCH - Semantic equivalence verified!"
else
    echo "  ❌ nRF52840: HASHES DIFFER"
    echo "     Original:  $NRF_ORIG_HASH"
    echo "     Generated: $NRF_GEN_HASH"
fi
echo ""

# Restore nRF5x original
echo "► Restoring original nRF5x driver..."
cd /Users/nanda/Documents/Nanda/Projects/rust/tock-all/tock/chips/nrf5x/src
mv /tmp/nrf5x_temp_backup.rs temperature.rs
echo "✅ nRF5x original restored"
echo ""

# ============================================================================
# Summary
# ============================================================================
echo "╔═══════════════════════════════════════════════════════════════════════════╗"
echo "║                           VERIFICATION SUMMARY                            ║"
echo "╠═══════════════════════════════════════════════════════════════════════════╣"

if [ "$ESP32_ORIG_HASH" = "$ESP32_GEN_HASH" ]; then
    echo "║  ESP32-C3:   ✅ MATCH - Binary identical                                  ║"
else
    echo "║  ESP32-C3:   ❌ DIFFER                                                    ║"
fi

if [ "$NRF_ORIG_HASH" = "$NRF_GEN_HASH" ]; then
    echo "║  nRF52840:   ✅ MATCH - Binary identical                                  ║"
else
    echo "║  nRF52840:   ❌ DIFFER                                                    ║"
fi

echo "╚═══════════════════════════════════════════════════════════════════════════╝"
echo ""

