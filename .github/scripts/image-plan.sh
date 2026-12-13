#!/usr/bin/env bash
# Decide which images in .github/images.json need building between two commits.
#
#   image-plan.sh <base-commit|""> <head-commit>
#
# An image is rebuilt when any of its inputs changed: the files its Dockerfile
# COPYs (stage copies with --from excluded), the Dockerfile itself, and its
# build context's .dockerignore. Everything is rebuilt when the base is empty
# or unknown, or when this planning (images.json, the workflow, this script)
# changed. A Dockerfile line this script can't read (ADD, a continued COPY, the
# JSON form) rebuilds that image rather than guess.
#
# Prints the plan, and when GITHUB_OUTPUT is set writes:
#   build  JSON array of images.json entries to build
#   retag  JSON array of service names whose existing image is reused
set -euo pipefail

base="${1:-}"
head="${2:?usage: image-plan.sh <base|\"\"> <head>}"
cd "$(git rev-parse --show-toplevel)"

images=.github/images.json
planning=(".github/images.json" ".github/workflows/docker-publish.yml" ".github/scripts/image-plan.sh")

build_all=""
if [ -z "$base" ]; then
  build_all="no successful base run"
elif ! git cat-file -e "${base}^{commit}" 2>/dev/null; then
  build_all="base $base not in history"
elif [ -n "$(git diff --name-only "$base" "$head" -- "${planning[@]}")" ]; then
  build_all="image planning changed"
fi

# Join a build context and a COPY source into a repository pathspec.
join_path() {
  local ctx="${1%/}" src="${2#./}"
  src="${src%/}"
  if [ "$src" = "." ] || [ -z "$src" ]; then
    printf '%s\n' "$ctx"
  elif [ "$ctx" = "." ]; then
    printf '%s\n' "$src"
  else
    printf '%s/%s\n' "$ctx" "$src"
  fi
}

# Print the pathspecs an image depends on, or "!<reason>" if the Dockerfile
# has a shape this script does not read.
image_inputs() {
  local dockerfile="$1" ctx="$2" line words i
  printf '%s\n' "$dockerfile" "$(join_path "$ctx" .dockerignore)"
  while IFS= read -r line; do
    case "$line" in
      *'\') printf '!continued COPY line\n'; return ;;
    esac
    read -r -a words <<< "$line"
    words=("${words[@]:1}")                      # drop COPY
    while [ "${#words[@]}" -gt 0 ] && [[ "${words[0]}" == --* ]]; do
      [[ "${words[0]}" == --from=* ]] && continue 2  # stage copy: not a repo input
      words=("${words[@]:1}")
    done
    if [ "${#words[@]}" -gt 0 ] && [[ "${words[0]}" == \[* ]]; then
      printf '!JSON-form COPY\n'; return
    fi
    for ((i = 0; i < ${#words[@]} - 1; i++)); do
      join_path "$ctx" "${words[$i]}"
    done
  done < <(grep -E '^[[:space:]]*COPY[[:space:]]' "$dockerfile" || true)
  if grep -qE '^[[:space:]]*ADD[[:space:]]' "$dockerfile"; then
    printf '!ADD instruction\n'
  fi
}

build='[]'
retag='[]'
count=$(jq length "$images")
for ((n = 0; n < count; n++)); do
  entry=$(jq -c ".[$n]" "$images")
  service=$(jq -r .service <<< "$entry")
  dockerfile=$(jq -r .dockerfile <<< "$entry")
  context=$(jq -r .context <<< "$entry")

  reason="$build_all"
  if [ -z "$reason" ]; then
    mapfile -t inputs < <(image_inputs "$dockerfile" "$context")
    for p in "${inputs[@]}"; do
      if [[ "$p" == '!'* ]]; then
        reason="cannot read $dockerfile (${p#!})"
        echo "::warning file=$dockerfile::image-plan: ${p#!}, rebuilding $service" >&2
        break
      fi
    done
    if [ -z "$reason" ]; then
      changed=$(git diff --name-only "$base" "$head" -- "${inputs[@]}" | head -3)
      [ -n "$changed" ] && reason="changed: $(tr '\n' ' ' <<< "$changed")"
    fi
  fi

  if [ -n "$reason" ]; then
    build=$(jq -c --argjson e "$entry" '. + [$e]' <<< "$build")
    printf 'build  %-22s %s\n' "$service" "$reason"
  else
    retag=$(jq -c --arg s "$service" '. + [$s]' <<< "$retag")
    printf 'retag  %-22s unchanged since %s\n' "$service" "${base:0:7}"
  fi
done

if [ -n "${GITHUB_OUTPUT:-}" ]; then
  {
    echo "build=$build"
    echo "retag=$retag"
  } >> "$GITHUB_OUTPUT"
fi
