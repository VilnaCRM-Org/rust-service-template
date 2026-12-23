#!/bin/sh
# Give an existing service the deploy files that it owns, which the template sync never brings.
#
# Usage: scripts/provision-service-files.sh TEMPLATE_CHECKOUT [SERVICE_DIR]
#
# Copies each service-owned path from TEMPLATE_CHECKOUT when SERVICE_DIR (default .) does not have it.
# An existing file is never touched, so a second run changes nothing. release.yaml is not copied: only
# the release workflow writes it. POSIX shell, so that it runs on macOS and Linux.
# Exit status: 0 done; 1 a copy failed; 2 usage error.
set -eu

if [ $# -lt 1 ] || [ $# -gt 2 ] || [ -z "$1" ]; then
  echo "usage: scripts/provision-service-files.sh TEMPLATE_CHECKOUT [SERVICE_DIR]" >&2
  exit 2
fi
source_dir=$1
target_dir=${2:-.}
if [ ! -d "$source_dir/deploy/chart" ]; then
  echo "provision-service-files: $source_dir holds no deploy/chart" >&2
  exit 2
fi
if [ ! -d "$target_dir" ]; then
  echo "provision-service-files: $target_dir is not a directory" >&2
  exit 2
fi
target_dir=$(cd "$target_dir" && pwd)
cd "$source_dir"

# Keep in step with .templatesyncignore.
for path in deploy/chart/Chart.yaml deploy/chart/Chart.lock deploy/chart/vilna-service.digest \
  deploy/chart/values.yaml deploy/chart/values-*.yaml deploy/chart/tests deploy/routes deploy/flags \
  deploy/kafka deploy/verify/smoke; do
  [ -e "$path" ] || continue
  find "$path" -type f | LC_ALL=C sort | while IFS= read -r file; do
    [ -e "$target_dir/$file" ] && continue
    mkdir -p "$target_dir/$(dirname "$file")"
    cp "$file" "$target_dir/$file"
    echo "provision-service-files: created $file"
  done
done
