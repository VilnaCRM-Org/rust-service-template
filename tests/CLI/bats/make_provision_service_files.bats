#!/usr/bin/env bats
# bats file_tags=repository
# `make provision-service-files`: create the service-owned deploy files, never overwrite one.

load test_helper

setup() {
  _common_setup
  service="${BATS_TEST_TMPDIR}/service"
  mkdir -p "${service}"
}

teardown() {
  restore_planted
}

@test "make provision-service-files needs a template checkout" {
  run make --no-print-directory provision-service-files
  assert_failure
  assert_output --partial "usage:"
}

@test "it creates the service-owned files and not the release record" {
  run scripts/provision-service-files.sh "${REPO_ROOT}" "${service}"
  assert_success
  assert_file_exists "${service}/deploy/chart/values.yaml"
  assert_file_exists "${service}/deploy/chart/values-prod.yaml"
  assert_file_exists "${service}/deploy/routes/service.json"
  assert_file_exists "${service}/deploy/flags/test.yaml"
  assert_file_exists "${service}/deploy/kafka/topics.yaml"
  assert_file_not_exists "${service}/deploy/chart/release.yaml"
  assert_file_not_exists "${service}/deploy/chart/templates/all.yaml"
}

@test "it leaves an existing file untouched and a second run changes nothing" {
  mkdir -p "${service}/deploy/chart"
  echo 'mine' >"${service}/deploy/chart/values.yaml"
  run scripts/provision-service-files.sh "${REPO_ROOT}" "${service}"
  assert_success
  assert_equal "$(cat "${service}/deploy/chart/values.yaml")" mine
  run scripts/provision-service-files.sh "${REPO_ROOT}" "${service}"
  assert_success
  refute_output
}

@test "it refuses a source without a deploy chart" {
  run scripts/provision-service-files.sh "${BATS_TEST_TMPDIR}" "${service}"
  assert_failure 2
}
