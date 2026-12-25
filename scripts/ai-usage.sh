#!/usr/bin/env bash
# Prints the figures for docs/ai-usage.md that the repository itself can give: commits made by the agent and by
# people, and the dates the work spans. Token totals, cost and models come from the usage dashboard instead.
set -euo pipefail

agent=$(git log --format='%ae' | grep -c '^noreply@anthropic.com$' || true)
total=$(git rev-list --count HEAD)
first=$(git log --format='%ad' --date=short | tail -n 1)
last=$(git log -1 --format='%ad' --date=short)
days=$(git log --format='%ad' --date=short | sort -u | wc -l)

echo "Agent-driven commits: ${agent} of ${total}"
echo "Work spans: ${first} to ${last}, with commits on ${days} days"
