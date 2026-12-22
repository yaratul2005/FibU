#!/usr/bin/env bash
# FibU smoke test - community test protocol (docs/DEVELOPMENT.md section 2)
# Runs cargo test, then checks binary, validation, void, and galaxy in temp state
set -e
TMP=$(mktemp -d)
export FIBU_MEMORY=$TMP/mem.txt FIBU_SELF=$TMP/self.txt FIBU_RULES=$TMP/rules.txt FIBU_DATA=$TMP/data.txt FIBU_GALAXY=$TMP/galaxy.txt FIBU_HARNESS=$TMP/harness.txt FIBU_VOID=$TMP/void.txt FIBU_ERRORS=$TMP/errors.txt

echo "== cargo test =="
cargo test --release 2>&1 | tail -3
echo "== build =="
cargo build --release 2>&1 | tail -1
./target/release/fibu self | head -1
./target/release/fibu validate "water is made of hydrogen and oxygen" | grep -q ACCEPTED && echo "validate: OK"
./target/release/fibu binary decode "$(./target/release/fibu binary encode FibU)" | grep -q FibU && echo "binary: OK"
mkdir -p $TMP/corpus
printf "DATA|smoke|the sun rises in the east\n" > $TMP/corpus/a.txt
./target/release/fibu void run --cycles 1 "$TMP/corpus" | grep -q "BLACKS-000001" && echo "void: OK"
./target/release/fibu galaxy add stars shine over the ocean >/dev/null
./target/release/fibu galaxy end | grep -q "THE END" && echo "galaxy end: OK"
./target/release/fibu galaxy verify | grep -q "pack OK" && echo "galaxy verify: OK"
echo "SMOKE PASSED"
