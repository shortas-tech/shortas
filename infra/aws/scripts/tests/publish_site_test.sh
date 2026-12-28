#!/bin/bash
# Tests publish-site.sh against stand-ins for aws and docker: the bucket is a
# directory. Changes nothing outside a temporary one, and needs only jq.
set -euo pipefail
script="${PUBLISH_SITE:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/publish-site.sh}"
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
export T
mkdir "$T/bin"

cat > "$T/bin/docker" <<'STUB'
#!/bin/bash
case "$1" in
  pull | rm) ;;
  create) echo container ;;
  cp) cp -r "$T/image" "${@: -1}" ;;
  *) echo "unexpected: docker $*" >&2; exit 1 ;;
esac
STUB
# Writes the order of changes to $T/log and each file's caching to $T/caching.
cat > "$T/bin/aws" <<'STUB'
#!/bin/bash
set -euo pipefail
arg() { local want="$1"; shift; while [ $# -gt 0 ]; do [ "$1" != "$want" ] || { echo "$2"; return; }; shift; done; }
cache=$(arg --cache-control "$@")
[ "${3:-}" != --only-show-errors ] || set -- "$1" "$2" "${@:4}"
put() { mkdir -p "$(dirname "$T/bucket/$2")" "$(dirname "$T/caching/$2")"; cp "$1" "$T/bucket/$2"; echo "$cache" > "$T/caching/$2"; echo "put $2" >> "$T/log"; }
key() { local path="${1#s3://bucket}"; echo "${path#/}"; }
case "$1 $2" in
  "s3api list-objects-v2")
    cd "$T/bucket"
    find . -type f -path "./$(arg --prefix "$@")*" -printf '%P\t%TY-%Tm-%TdT%TH:%TM:%.2TS+00:00\n' \
      | jq -Rn '[inputs | split("\t") | {Key: .[0], LastModified: .[1]}] | if length > 0 then {Contents: .} else empty end' ;;
  "s3api head-object") [ -f "$T/bucket/$(arg --key "$@")" ] ;;
  "s3 sync")
    prefix=$(key "$4")
    find "$3" -type f -printf '%P\n' | sort | while read -r f; do [ -f "$T/bucket/$prefix/$f" ] || put "$3/$f" "$prefix/$f"; done ;;
  "s3 rm") rm "$T/bucket/$(key "$3")"; echo "rm $(key "$3")" >> "$T/log" ;;
  "s3 cp")
    if [[ "$3" == s3://* ]]; then mkdir -p "$(dirname "$4")"; cp "$T/bucket/$(key "$3")" "$4"
    elif [[ " $* " == *" --recursive "* ]]; then
      find "$3" -type f -printf '%P\n' | sort | while read -r f; do
        take=true
        for ((i = 5; i <= $#; i++)); do
          next=$((i + 1))
          # shellcheck disable=SC2053 # patterns, as in the AWS CLI
          case "${!i}" in
            --exclude) [[ "$f" != ${!next} ]] || take=false ;;
            --include) [[ "$f" != ${!next} ]] || take=true ;;
          esac
        done
        [ "$take" = false ] || put "$3/$f" "$f"
      done
    else put "$3" "$(key "$4")"; fi ;;
  "cloudfront create-invalidation") echo "invalidate" >> "$T/log"; echo I1 ;;
  "cloudfront wait") ;;
  *) echo "unexpected: aws $*" >&2; exit 1 ;;
esac
STUB
chmod +x "$T/bin/"*
export PATH="$T/bin:$PATH" TZ=UTC

failures=0
ok() { # name, then a command that must succeed
  local name="$1"; shift
  if "$@"; then echo "ok    $name"; else echo "FAIL  $name"; failures=$((failures + 1)); sed 's/^/      | /' <<< "exit $code"$'\n'"$out"$'\n'"$(cat "$T/log")"; fi
}
image() { # path=content ...
  rm -rf "$T/image"; mkdir "$T/image"
  local file
  for file in "$@" 50x.html=nginx env.js=image; do mkdir -p "$(dirname "$T/image/${file%%=*}")"; echo "${file#*=}" > "$T/image/${file%%=*}"; done
}
app() { # version, then files as for image
  local js="static/js/main.$1.js"; shift
  image index.html="$js" favicon.ico=icon "$js=$js" "asset-manifest.json={\"files\": {\"main.js\": \"/$js\", \"index.html\": \"/index.html\"}}" "$@"
}
guide() { local css="_astro/page.$1.css"; shift; image index.html="$css" 404.html=missing "$css=$css" pagefind/entry.json="$css" "$@"; }
# The landing site: pages, with an app's list of files.
landing() { local version="$1"; shift; app "$version" 404.html=missing "$@"; }
empty() { rm -rf "$T/bucket" "$T/caching"; mkdir "$T/bucket" "$T/caching"; echo terraform > "$T/bucket/env.js"; }
publish() { : > "$T/log"; code=0; out=$("$script" image bucket distribution 2>&1) || code=$?; }
age() { touch -d "$2 days ago" "$T/bucket/$1"; }
has() { [ -f "$T/bucket/$1" ]; }
hasnt() { ! has "$1"; }
cached() { [ "$(cat "$T/caching/$1")" = "$2" ]; }
after() { [ "$(grep -nxF "put $1" "$T/log" | cut -d: -f1)" -gt "$(grep -nxF "put $2" "$T/log" | cut -d: -f1)" ]; }
year="public, max-age=31536000, immutable"

# ── Apps ─────────────────────────────────────────────────────────────────
empty; app 1; publish
ok "an app is published" [ "$code" = 0 ]
ok "its page comes after its files" after index.html static/js/main.1.js
ok "its page is not kept by browsers" cached index.html no-cache
ok "its hashed files are kept" cached static/js/main.1.js "$year"
ok "its icons are kept for a day" cached favicon.ico "public, max-age=86400"
ok "nginx's own page is left out" hasnt 50x.html
ok "the settings stay Terraform's" grep -qx terraform "$T/bucket/env.js"
age static/js/main.1.js 90
app 2; publish
ok "a file replaced now stays, however old" has static/js/main.1.js
age static/js/main.1.js 31; age static/js/main.2.js 31
publish
ok "one replaced 30 days ago goes" hasnt static/js/main.1.js
ok "one in use stays" has static/js/main.2.js

# ── Pages ────────────────────────────────────────────────────────────────
empty; guide 1 domains/index.html=domains; publish
ok "pages are published" [ "$code" = 0 ]
ok "with every page" has domains/index.html
ok "and the page for unknown addresses" has 404.html
ok "pages come after their files" after domains/index.html _astro/page.1.css
ok "and after the search index" after domains/index.html pagefind/entry.json
for file in index.html domains/index.html 404.html pagefind/entry.json; do ok "$file is not kept by browsers" cached "$file" no-cache; done
ok "hashed files are kept" cached _astro/page.1.css "$year"
ok "nginx's own page is left out" hasnt 50x.html

find "$T/bucket" -type f ! -name asset-manifest.json -exec sha256sum {} + | sort > "$T/before"
publish
ok "publishing again succeeds" [ "$code" = 0 ]
find "$T/bucket" -type f ! -name asset-manifest.json -exec sha256sum {} + | sort > "$T/again"
ok "and changes nothing" cmp -s "$T/before" "$T/again"
ok "and removes nothing" [ "$(grep -c ^rm "$T/log")" = 0 ]

age _astro/page.1.css 90
guide 2 domains/index.html=domains new/index.html=new pagefind/new.json=new; publish
ok "a new page is added" has new/index.html
ok "a file replaced now stays, however old" has _astro/page.1.css
age _astro/page.1.css 31
guide 1 domains/index.html=domains; publish
ok "going back removes the new page" hasnt new/index.html
ok "and its part of the search index" hasnt pagefind/new.json
ok "and brings back the page before" grep -qx _astro/page.1.css "$T/bucket/index.html"
ok "with its files, however old" has _astro/page.1.css
ok "the settings stay Terraform's" grep -qx terraform "$T/bucket/env.js"
age _astro/page.2.css 31; publish
ok "files replaced 30 days ago go" hasnt _astro/page.2.css

# ── Pages built like an app ──────────────────────────────────────────────
empty; app 1 old.png=old; publish
landing 2 terms/index.html=terms; publish
ok "an app can become a site of pages" [ "$code" = 0 ]
ok "with every page" has terms/index.html
ok "and the page for unknown addresses" has 404.html
ok "pages come after their files" after terms/index.html static/js/main.2.js
for file in index.html terms/index.html 404.html; do ok "$file is not kept by browsers" cached "$file" no-cache; done
ok "hashed files are kept" cached static/js/main.2.js "$year"
ok "the app's files stay for open tabs" has static/js/main.1.js
ok "what it no longer has goes" hasnt old.png
ok "its own list of files is used" grep -q '"index.html"' "$T/bucket/asset-manifest.json"
ok "the settings stay Terraform's" grep -qx terraform "$T/bucket/env.js"
landing 2; publish
ok "a page that is no longer published goes" hasnt terms/index.html

# ── Neither ──────────────────────────────────────────────────────────────
for files in "index.html=x" "index.html=x 404.html=x" "404.html=x _astro/a.css=x"; do
  empty
  # shellcheck disable=SC2086 # a list of files
  image $files; publish
  ok "an image with only ${files//=x/} is refused" [ "$code" != 0 ]
  ok "and nothing is changed" [ ! -s "$T/log" ]
done

echo
[ "$failures" = 0 ] && echo "all passed" || { echo "$failures failed"; exit 1; }
