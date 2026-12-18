#!/bin/bash
# The gates: tools/gates.py (backlog G-DRIVER; docs/gates-design.md), the
# tier full, which is every gate as this script ran them before the driver.
# Usage: tools/gates.sh [gate ...]; the tier smoke (2 to 3 minutes):
# tools/gates.py --tier smoke; tools/gates.py stop.
cd "$(dirname "$0")/.." || exit 2
exec python3 tools/gates.py --tier full "$@"
