#!/usr/bin/env bash
#
# new-feature.sh — spin up an ISOLATED git worktree for one feature so features
# can be built fully in parallel. Rendered from a template by /cohorte-setup;
# the double-underscore tokens below are substituted from PIPELINE.md §isolation.
# (This comment deliberately avoids spelling the token pattern: /cohorte-check flags any
# leftover double-underscore-caps token in the RENDERED script as unrendered.)
#
# Usage:  scripts/new-feature.sh <feature_id>
#
# Creates a sibling worktree ../francois-<id> on branch
# feat/<id> (off main) with its own isolation slot:
#   • its own demo webview port   1520 + slot
# No database. `npm run dev:app` always takes port 1420, so only one worktree
# at a time can run the native app. Slot 0 = main checkout. New worktrees get slot >= 1.

set -euo pipefail

id="${1:-}"
if [[ -z "$id" || $# -gt 1 ]]; then
  echo "usage: scripts/new-feature.sh <feature_id>" >&2
  exit 1
fi
# The id becomes a branch name, a directory, a database name and a slot key: kebab-case only
# (what /cohorte-spec assigns), so nothing downstream has to quote or escape it.
if [[ ! "$id" =~ ^[a-z0-9][a-z0-9-]{0,62}$ ]]; then
  echo "error: feature id \"$id\" must be kebab-case (a-z, 0-9, -; at most 63 chars), as /cohorte-spec assigns it" >&2
  exit 2
fi

repo_root="$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)"
branch="feat/${id}"
worktree_dir="$(dirname "$repo_root")/francois-${id}"

registry_dir="$repo_root/.worktrees"
registry="$registry_dir/slots.tsv"
mkdir -p "$registry_dir"
touch "$registry"

if [[ -e "$worktree_dir" ]]; then
  echo "error: $worktree_dir already exists" >&2
  exit 1
fi

slot="$(awk -F'\t' -v id="$id" '$1==id{print $2}' "$registry" | head -n1)"
if [[ -z "$slot" ]]; then
  slot=1
  while awk -F'\t' -v s="$slot" '$2==s{found=1} END{exit !found}' "$registry"; do
    slot=$((slot + 1))
  done
  printf '%s\t%s\n' "$id" "$slot" >>"$registry"
fi

web_port=$((1520 + slot))

echo "→ feature '$id' → slot $slot   (web :$web_port)"
echo "→ creating worktree $worktree_dir on $branch (off main)"
# Branch off the REMOTE ref when it exists: `git fetch origin <branch>` updates
# origin/<branch>, never the local one, so branching off the local ref silently
# started every feature from wherever the local default branch last sat.
git -C "$repo_root" fetch --quiet origin main || true
base=main
if git -C "$repo_root" rev-parse --verify -q "origin/main" >/dev/null 2>&1; then
  base="origin/main"
fi
git -C "$repo_root" worktree add --no-track -b "$branch" "$worktree_dir" "$base"   # never track the default branch

# --- carry the feature's UNCOMMITTED files into the new worktree --------------
# The worktree starts from the remote default branch, but a frozen spec is not committed
# until /cohorte-ship: specs/<id>.md, specs/design/<id>.md and (once /cohorte-build has
# authored it) the contract file <contract.path>/<id>.<ext> exist only in THIS checkout, and
# /cohorte-build in the worktree then refused ("no frozen spec"). Copy every untracked or
# modified, non-ignored file whose name is `<id>.<anything>` — no profile parsing needed, and
# the worktree is brand new (the script refuses an existing one), so nothing of its own is
# overwritten. Gitignored buffers (specs/reports/) stay behind: they describe this checkout.
carried=0
while IFS= read -r rel; do
  [[ -n "$rel" && -f "$repo_root/$rel" ]] || continue
  case "${rel##*/}" in "$id".*) ;; *) continue ;; esac
  mkdir -p "$(dirname "$worktree_dir/$rel")"
  cp -p "$repo_root/$rel" "$worktree_dir/$rel"
  echo "→ carried $rel into the worktree"
  carried=$((carried + 1))
done < <(git -C "$repo_root" ls-files --others --modified --exclude-standard)
if [[ "$carried" -gt 0 ]]; then
  echo "   the worktree's copies are now the ones that evolve; delete the main checkout's once you"
  echo "   are working there (git pull refuses to overwrite an untracked file when the PR merges)"
else
  echo "   ! no uncommitted specs/${id}.md found to carry — /cohorte-build in the worktree needs a frozen spec" >&2
fi

# Replace (or append) KEY=VALUE in a dotenv file — one definitive line per key.
set_env() {
  local file="$1" key="$2" value="$3" tmp
  if [[ -s "$file" && -n "$(tail -c1 "$file")" ]]; then printf '\n' >>"$file"; fi
  tmp="$(mktemp)"
  grep -vE "^${key}=" "$file" >"$tmp" || true
  mv "$tmp" "$file"
  printf '%s=%s\n' "$key" "$value" >>"$file"
}

# --- local dev env files (COH-43) ---------------------------------------------
# A dev server / e2e that needs local env declares it with a committed example next to it
# (`.dev.vars.example`, `.env.example`). The real file (`.dev.vars`, `.env`) is never committed:
# when the main checkout has none, it is created ONCE from the example with safe local values
# only (DEV_LOGIN=1, a freshly generated SESSION_SECRET, MAIL_TRANSPORT=log — never a real
# secret), kept out of git through .git/info/exclude; then each new worktree gets a copy.
rand_secret() { openssl rand -hex 32 2>/dev/null || od -An -tx1 -N32 /dev/urandom | tr -d ' \n'; }
while IFS= read -r example; do
  [[ -n "$example" ]] || continue
  local_rel="${example%.example}"
  src="$repo_root/$local_rel"
  if [[ ! -f "$src" ]]; then
    cp "$repo_root/$example" "$src"
    grep -qE '^DEV_LOGIN=' "$src" && set_env "$src" DEV_LOGIN 1
    grep -qE '^SESSION_SECRET=' "$src" && set_env "$src" SESSION_SECRET "$(rand_secret)"
    grep -qE '^MAIL_TRANSPORT=' "$src" && set_env "$src" MAIL_TRANSPORT log
    echo "→ created $local_rel from $example (local dev values only)"
  fi
  if ! git -C "$repo_root" check-ignore -q "$local_rel" 2>/dev/null; then
    printf '%s\n' "/$local_rel" >> "$(git -C "$repo_root" rev-parse --git-common-dir)/info/exclude"
  fi
  if [[ ! -f "$worktree_dir/$local_rel" ]]; then
    mkdir -p "$(dirname "$worktree_dir/$local_rel")"
    cp -p "$src" "$worktree_dir/$local_rel"
    echo "→ copied $local_rel into the worktree"
  fi
done < <(git -C "$repo_root" ls-files -- '.dev.vars.example' '*/.dev.vars.example' '.env.example' '*/.env.example' | sort -u)

# The build creates dist/, which the Rust crate needs to compile (tauri frontendDist).
echo "→ ${repo_root##*/} install (shared store)"
( cd "$worktree_dir" && npm install && npm run build )

cat <<EOF

✓ worktree ready: $worktree_dir   (branch $branch, slot $slot)
  web  http://localhost:$web_port

Run it alongside other worktrees:
  cd $worktree_dir && VITE_FRANCOIS_DEMO=1 npm run dev -- --port $web_port --strictPort
  /cohorte-build $id → test → /cohorte-review $id → /cohorte-ship $id   (spec carried in: $carried file(s))

Tear down when merged:  scripts/remove-feature.sh $id
EOF
