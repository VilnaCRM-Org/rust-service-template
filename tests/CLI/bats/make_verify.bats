#!/usr/bin/env bats
# bats file_tags=repository
# `make verify-deployed` and deploy/verify/readonly.sh: the checks of a deployed service.

load test_helper

setup() {
  _common_setup
  stubs="${BATS_TEST_TMPDIR}/bin"
  calls="${BATS_TEST_TMPDIR}/calls"
  mkdir -p "${stubs}"
  : >"${calls}"
  # shellcheck disable=SC2016 # the stub expands this when it runs
  printf '#!/bin/sh\necho "curl $*" >>"%s"\nprintf "%%s" "${STUB_STATUS:-200}"\n' "${calls}" >"${stubs}/curl"
  # shellcheck disable=SC2016 # the stub expands this when it runs
  printf '#!/bin/sh\necho "docker $*" >>"%s"\ncase "$*" in *"${STUB_FAIL:-no-such-lane}"*) exit 1 ;; esac\n' \
    "${calls}" >"${stubs}/docker"
  chmod +x "${stubs}/curl" "${stubs}/docker"
  export PATH="${stubs}:${PATH}" DOCKER="${stubs}/docker"
}

teardown() {
  restore_planted
}

@test "readonly.sh sends a GET and compares the status" {
  run deploy/verify/readonly.sh GET http://service.invalid/api/health 204
  assert_failure 1
  STUB_STATUS=204 run deploy/verify/readonly.sh GET http://service.invalid/api/health 204
  assert_success
}

@test "readonly.sh refuses a write method and sends nothing" {
  for method in POST PUT PATCH DELETE get; do
    run deploy/verify/readonly.sh "${method}" http://service.invalid/
    assert_failure 2
  done
  run cat "${calls}"
  refute_output
}

@test "readonly.sh refuses an address that is not http and sends nothing" {
  run deploy/verify/readonly.sh GET file:///etc/hostname
  assert_failure 2
  run cat "${calls}"
  refute_output
}

@test "make verify-deployed needs an address" {
  run make --no-print-directory verify-deployed
  assert_failure
  assert_output --partial "usage:"
}

@test "without WRITES every lane only reads" {
  run make --no-print-directory verify-deployed VERIFY_URL=http://service.invalid
  assert_success
  assert_output --partial "every lane passed"
  run cat "${calls}"
  assert_output --partial "WRITES=false"
  assert_output --partial "--include-method=GET"
}

@test "WRITES=true lets k6 and Schemathesis write" {
  run make --no-print-directory verify-deployed VERIFY_URL=http://service.invalid WRITES=true
  assert_success
  run cat "${calls}"
  assert_output --partial "WRITES=true"
  refute_output --partial "--include-method=GET"
}

@test "an exported WRITES does not make make write" {
  WRITES=true run make --no-print-directory verify-deployed VERIFY_URL=http://service.invalid
  assert_success
  run cat "${calls}"
  assert_output --partial "WRITES=false"
}

@test "a failed lane is named and the others still run" {
  STUB_FAIL=gate.js run make --no-print-directory verify-deployed VERIFY_URL=http://service.invalid
  assert_failure
  assert_output --partial "failed lanes: smoke"
  assert_output --partial "lane schemathesis"
}

@test "a lane that cannot run fails and is named" {
  run env -u SCHEMATHESIS_IMAGE -u K6_IMAGE deploy/verify/run.sh http://service.invalid
  assert_failure 1
  assert_output --partial "failed lanes: smoke schemathesis"
}
