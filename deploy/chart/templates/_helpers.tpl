{{/* Name of the Secret that is created outside the chart. The chart never renders it. */}}
{{- define "service.secretName" -}}
{{- printf "%s-env" (index .Values "vilna-service").name -}}
{{- end -}}

{{/*
A Go duration of whole seconds, such as "10s", as a number. The chart refuses other forms so that the
shutdown budget below can be compared.
*/}}
{{- define "service.seconds" -}}
{{- if not (regexMatch "^[0-9]+s$" .) -}}
{{- fail (printf "service: SHUTDOWN_GRACE_PERIOD %q must be whole seconds, such as 10s" .) -}}
{{- end -}}
{{- trimSuffix "s" . | int -}}
{{- end -}}

{{/*
Every object of the library. The library only mounts its ConfigMap, so the Rollout gets the
reference to the Secret here; the render fails when the library no longer has the place for it.
*/}}
{{- define "service.objects" -}}
{{- $v := index .Values "vilna-service" -}}
{{- $grace := get ($v.config | default dict) "SHUTDOWN_GRACE_PERIOD" -}}
{{- if and $grace (gt (include "service.seconds" $grace | int) (int $v.drainSeconds)) -}}
{{- fail (printf "service: SHUTDOWN_GRACE_PERIOD %s is longer than drainSeconds %d" $grace (int $v.drainSeconds)) -}}
{{- end -}}
{{- $out := include "vilna-service.all" . -}}
{{- if .Values.secretEnv.enabled -}}
{{- $place := "\n( +)envFrom:\n" -}}
{{- if ne (len (regexFindAll $place $out -1)) 1 -}}
{{- fail "service: the library chart renders no single envFrom to add the Secret to; set config or adapt service.objects" -}}
{{- end -}}
{{- $secret := printf "\n${1}envFrom:\n${1}  - secretRef:\n${1}      name: %q\n" (include "service.secretName" .) -}}
{{- $out = regexReplaceAll $place $out $secret -}}
{{- end -}}
{{- $out -}}
{{- end -}}
