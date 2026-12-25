#!/bin/bash
# Publishes a site from its image, so AWS serves the same build as Hetzner.
#
#   publish-site.sh <image> <bucket> <CloudFront distribution>
#
# Open tabs keep working: files of earlier versions stay for 30 days after they
# were replaced. env.js belongs to Terraform and is never touched.
set -euo pipefail
image="${1:?usage: publish-site.sh <image> <bucket> <distribution>}" bucket="${2:?}" distribution="${3:?}"

work=$(mktemp -d)
container=""
cleanup() {
  [ -z "$container" ] || docker rm "$container" > /dev/null
  rm -rf "$work"
}
trap cleanup EXIT

docker pull -q "$image" > /dev/null
container=$(docker create "$image")
docker cp -q "$container:/usr/share/nginx/html" "$work/site"
cd "$work/site"
rm -f env.js 50x.html # 50x.html is nginx's own
[ -f index.html ] && [ -f asset-manifest.json ] && [ -d static ] || { echo "$image has no site in it" >&2; exit 1; }

# What the bucket has under static/, with dates, and which of it is in use now.
aws s3api list-objects-v2 --bucket "$bucket" --prefix static/ --output json > "$work/listing.json"
jq -r '.Contents // [] | .[].Key' "$work/listing.json" | sort > "$work/present"
in_use() { jq -r '.files[] | ltrimstr("/") | select(startswith("static/"))' "$1" | sort; }
if aws s3api head-object --bucket "$bucket" --key asset-manifest.json > /dev/null 2>&1; then
  aws s3 cp --only-show-errors "s3://$bucket/asset-manifest.json" "$work/old.json"
  in_use "$work/old.json" > "$work/replaced-now"
else
  : > "$work/replaced-now"
fi
find static -type f | sort > "$work/new"
comm -23 "$work/replaced-now" "$work/new" | comm -12 - "$work/present" > "$work/replaced"

# New files first, the page that asks for them last. Names under static/
# contain a hash of the content, so one that is there already is the same.
aws s3 sync static "s3://$bucket/static" --size-only --only-show-errors \
  --cache-control "public, max-age=31536000, immutable"
aws s3 cp . "s3://$bucket" --recursive --only-show-errors --cache-control "public, max-age=86400" \
  --exclude "static/*" --exclude index.html --exclude asset-manifest.json
aws s3 cp index.html "s3://$bucket/index.html" --only-show-errors --cache-control no-cache

# A file's date should be when it was replaced, so upload those once more.
while read -r key; do
  aws s3 cp "s3://$bucket/$key" "$work/replaced-files/$key" --only-show-errors
  aws s3 cp "$work/replaced-files/$key" "s3://$bucket/$key" --only-show-errors \
    --cache-control "public, max-age=31536000, immutable"
done < "$work/replaced"
limit=$(date -u -d "30 days ago" +%Y-%m-%dT%H:%M:%S)
jq -r --arg limit "$limit" '.Contents // [] | .[] | select(.LastModified < $limit) | .Key' "$work/listing.json" | sort \
  | comm -23 - "$work/new" | comm -23 - "$work/replaced" > "$work/expired"
while read -r key; do
  aws s3 rm "s3://$bucket/$key" --only-show-errors
done < "$work/expired"

# Last, because it says which files the next release replaces.
aws s3 cp asset-manifest.json "s3://$bucket/asset-manifest.json" --only-show-errors --cache-control no-cache

id=$(aws cloudfront create-invalidation --distribution-id "$distribution" --paths "/*" --query Invalidation.Id --output text)
aws cloudfront wait invalidation-completed --distribution-id "$distribution" --id "$id"
echo "  $(wc -l < "$work/new") files, $(wc -l < "$work/replaced") replaced, $(wc -l < "$work/expired") older than 30 days removed"
