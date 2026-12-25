#!/usr/bin/env bats
# bats file_tags=repository
# `make check-template-sync`: try the sync of the template on a copy of a service.

load test_helper

setup() {
  _common_setup
  template="${BATS_TEST_TMPDIR}/template"
  service="${BATS_TEST_TMPDIR}/My-Service"
  mkdir -p "${template}/scripts" "${template}/deploy/chart/templates" "${service}"
  cp scripts/provision-service-files.sh "${template}/scripts/"
  cp .templatesyncignore "${template}/"
  cp deploy/chart/{Chart.yaml,values.yaml,values-test.yaml,release.yaml} "${template}/deploy/chart/"
  cp deploy/chart/templates/all.yaml "${template}/deploy/chart/templates/"
  cp deploy/Tiltfile "${template}/deploy/"
  echo 'FROM scratch' >"${template}/Dockerfile"
  echo 'fn old() {}' >"${template}/old.rs"
  commit_all "${template}"
  cp "${template}/old.rs" "${service}/"
  rm "${template}/old.rs"
  commit_all "${template}"

  cp .templatesyncignore "${service}/"
  echo 'FROM alpine' >"${service}/Dockerfile"
  echo 'service' >"${service}/README.md"
  commit_all "${service}"
}

commit_all() {
  [[ -d "$1/.git" ]] || git init --quiet "$1"
  git -C "$1" add --all
  git -C "$1" -c user.name=t -c user.email=t@example.invalid commit --quiet --message change
}

teardown() {
  restore_planted
}

@test "make check-template-sync needs a service checkout" {
  run make --no-print-directory check-template-sync
  assert_failure
  assert_output --partial "usage:"
}

@test "a directory that is no checkout is a usage error" {
  run env GIT_CEILING_DIRECTORIES="${BATS_TEST_TMPDIR}" scripts/check-template-sync.sh "${BATS_TEST_TMPDIR}" "${template}"
  assert_failure 2
  assert_output --partial "is not a git checkout"
}

@test "both syncs pass, the service keeps its own files and neither checkout changes" {
  before="$(git -C "${service}" rev-parse HEAD) $(git -C "${template}" rev-parse HEAD)"
  run env KEEP_DIR="${BATS_TEST_TMPDIR}/kept" scripts/check-template-sync.sh "${service}" "${template}"
  assert_success
  assert_output --partial "first sync:"
  assert_output --partial "the values, the sealed file and release.yaml of the service are unchanged"
  assert_equal "$(git -C "${service}" rev-parse HEAD) $(git -C "${template}" rev-parse HEAD)" "${before}"
  assert_equal "$(git -C "${service}" status --porcelain)" ""
  assert_equal "$(git -C "${BATS_TEST_TMPDIR}/kept/service" remote)" ""
  assert_equal "$(cat "${BATS_TEST_TMPDIR}/kept/service/README.md")" "service"
  assert_equal "$(head -n 1 "${BATS_TEST_TMPDIR}/kept/service/Dockerfile")" "FROM scratch"
  run cat "${BATS_TEST_TMPDIR}/kept/service/deploy/chart/release.yaml"
  assert_line "service: my-service"
}

@test "it names the files that the template deleted" {
  run scripts/check-template-sync.sh "${service}" "${template}"
  assert_success
  assert_line "old.rs"
}

@test "a missing deploy line stops the check and ADD_IGNORES=1 adds it in the copy" {
  sed -i.bak '/^deploy\/chart\/values/d' "${service}/.templatesyncignore"
  rm "${service}/.templatesyncignore.bak"
  commit_all "${service}"
  run scripts/check-template-sync.sh "${service}" "${template}"
  assert_failure 1
  assert_line "deploy/chart/values.yaml"
  assert_line "deploy/chart/values-*.yaml"

  run env ADD_IGNORES=1 scripts/check-template-sync.sh "${service}" "${template}"
  assert_success
  run grep -c '^deploy/chart/values' "${service}/.templatesyncignore"
  assert_output "0"
}

@test "it names the deploy files of the service that the sync replaces" {
  mkdir -p "${service}/deploy"
  echo '# mine' >"${service}/deploy/Tiltfile"
  commit_all "${service}"
  run scripts/check-template-sync.sh "${service}" "${template}"
  assert_success
  assert_line "deploy/Tiltfile"
}

@test "a file that the service ignores is left to the service" {
  echo 'Dockerfile' >>"${service}/.templatesyncignore"
  commit_all "${service}"
  run scripts/check-template-sync.sh "${service}" "${template}"
  assert_success
  assert_output --partial "the service ignores Dockerfile"
}

@test "a service without an ignore list is refused" {
  git -C "${service}" rm --quiet .templatesyncignore
  commit_all "${service}"
  run scripts/check-template-sync.sh "${service}" "${template}"
  assert_failure 1
  assert_output --partial "has no .templatesyncignore"
}
