#!/usr/bin/env bash
#
# Collect, then grade. Two steps on purpose: the collector drives the app's own
# send path from a Rust test, and the grader is plain Node so its checks can be
# unit-tested without spending anything.
#
#   ./qa/prompt-suite/run.sh              # the whole suite
#   QA_ONLY=1,2,7 ./qa/prompt-suite/run.sh
#   QA_CASE=6.4   ./qa/prompt-suite/run.sh
#
# Needs SCALEWAY_API_KEY, which bills your Scaleway account, or a model on
# this computer (see below), which bills nothing.

set -euo pipefail
cd "$(dirname "$0")/../.."

if [ -f .env.integration ]; then
  set -a; . ./.env.integration; set +a
fi

# A model on this computer needs no Scaleway key: set QA_LOCAL_CHAT_URL and
# QA_LOCAL_CHAT_MODEL (and QA_LOCAL_CHAT_KEY_FILE if the engine has a key).
if [ -z "${SCALEWAY_API_KEY:-}" ] && [ -z "${QA_LOCAL_CHAT_URL:-}" ]; then
  echo "SCALEWAY_API_KEY is not set (copy .env.integration.example to .env.integration)." >&2
  exit 1
fi

cargo test --manifest-path src-tauri/Cargo.toml --lib qa_prompt_suite -- \
  --ignored --nocapture --test-threads=1

node qa/prompt-suite/score.mjs
