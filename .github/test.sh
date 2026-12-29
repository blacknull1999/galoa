#!/bin/bash
set -o pipefail
cargo test 2>&1 | tee test.log && exit 0
why=$(grep -aE -A8 'panicked at|^error' test.log | head -c 3000)
why=${why//'%'/%25}; why=${why//$'\r'/}; why=${why//$'\n'/%0A}
echo "::error title=Test::$why"
exit 1
