#!/usr/bin/env bash
# Usage: ./publish.sh <owner> [repo]     e.g. ./publish.sh nova-hq nova-hq   (owner = your org or username)
set -euo pipefail
OWNER="${1:?owner}"; REPO="${2:-nova-hq}"
DESC="Free Rust open sourced browser"
cd "$(dirname "$0")"
[ -d .git ] || { git init -b main; git add -A; git commit -m "Nova: browser source + landing page"; }
gh repo create "$OWNER/$REPO" --public --description "$DESC" --source=. --remote=origin --push
gh repo edit "$OWNER/$REPO" --description "$DESC" --homepage "https://$OWNER.github.io/$REPO/" \
  --add-topic rust --add-topic browser --add-topic open-source --add-topic linux --add-topic windows
for l in suggestion bug comment; do gh label create "$l" -R "$OWNER/$REPO" --force >/dev/null 2>&1 || true; done
gh repo edit "$OWNER/$REPO" --enable-issues --enable-discussions || true
# GitHub Pages from main so people can view the landing page
gh api -X POST "repos/$OWNER/$REPO/pages" -f "source[branch]=main" -f "source[path]=/" || true
echo "Repo: https://github.com/$OWNER/$REPO"
echo "Site (live in ~1 min): https://$OWNER.github.io/$REPO/"
