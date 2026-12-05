#!/usr/bin/env bash
# Push the source, tag v0.1.0, let CI build all three installers, then publish a
# (private) release with bilingual notes. Requires the gh token to have the 'workflow'
# scope so workflow files can be pushed.
set -euo pipefail
cd "$(dirname "$0")/.."

REPO="Nerdy-Prince/nerdy-prince-aegis"
TAG="v0.1.0"
NOTES="docs/RELEASE_NOTES_v0.1.0.md"

if ! gh auth status 2>&1 | grep -qi "'workflow'"; then
  cat >&2 <<'MSG'
The gh token is missing the 'workflow' scope, which GitHub requires to push
.github/workflows/*.yml. Grant it once, then re-run this script:

  gh auth refresh -h github.com -s workflow
MSG
  exit 1
fi

echo "==> Pushing main"
git push -u origin main

echo "==> Pushing tag $TAG"
git tag -a "$TAG" -m "Nerdy Prince Aegis $TAG" 2>/dev/null || echo "(tag exists locally)"
git push origin "$TAG"

echo "==> Waiting for the release workflow to appear…"
run_id=""
for _ in $(seq 1 40); do
  run_id="$(gh run list -R "$REPO" --workflow release.yml --limit 1 --json databaseId --jq '.[0].databaseId' 2>/dev/null || true)"
  if [ -n "$run_id" ] && [ "$run_id" != "null" ]; then break; fi
  sleep 10
done
if [ -z "$run_id" ] || [ "$run_id" = "null" ]; then
  echo "Could not find the release workflow run." >&2
  exit 1
fi

echo "==> Watching run $run_id (this can take a while: three native builds)"
gh run watch "$run_id" -R "$REPO" --exit-status

echo "==> Setting bilingual release notes and publishing"
gh release edit "$TAG" -R "$REPO" \
  --title "Nerdy Prince Aegis $TAG" \
  --notes-file "$NOTES" \
  --draft=false

echo "==> Done:"
gh release view "$TAG" -R "$REPO" --json url,assets --jq '{url, assets: [.assets[].name]}'
