{{/*
Objects that the library does not have. They are off by default, because the AppProject that the
platform generates for a service behind the edge admits no Job and no Deployment (docs/deployment.md).
*/}}

{{/* The context of the library helpers for one extra. Receives the root and the object name. */}}
{{- define "service.context" -}}
{{- $v := deepCopy (index .root.Values "vilna-service") -}}
{{- $_ := set $v "name" .name -}}
{{- toYaml (dict "v" $v) -}}
{{- end -}}

{{/*
The pod settings every extra shares. The name label differs from the Service name, so no extra
pod becomes a backend. No service account token is mounted.
*/}}
{{- define "service.podSpec" -}}
automountServiceAccountToken: false
enableServiceLinks: false
{{- with (index .Values "vilna-service").priorityClassName }}
priorityClassName: {{ . | quote }}
{{- end }}
securityContext:
  runAsNonRoot: true
  runAsUser: 65532
  seccompProfile:
    type: RuntimeDefault
volumes:
  - name: tmp
    emptyDir:
      sizeLimit: 64Mi
{{- end -}}

{{/* PreSync migration. Only DATABASE_URL comes from the Secret, never the whole Secret. */}}
{{- define "service.migrate" -}}
{{- if .Values.migrate.enabled -}}
{{- $v := index .Values "vilna-service" -}}
{{- $name := printf "%s-migrate" $v.name -}}
{{- $ctx := merge (dict "root" .) (include "service.context" (dict "root" . "name" $name) | fromYaml) -}}
apiVersion: batch/v1
kind: Job
metadata:
  name: {{ $name | quote }}
  namespace: {{ .Release.Namespace | quote }}
  labels:
    {{- include "vilna-service.labels" $ctx | nindent 4 }}
  annotations:
    argocd.argoproj.io/hook: PreSync
    argocd.argoproj.io/hook-delete-policy: BeforeHookCreation
spec:
  backoffLimit: 0
  activeDeadlineSeconds: {{ int .Values.migrate.activeDeadlineSeconds }}
  template:
    metadata:
      labels:
        {{- include "vilna-service.podLabels" $ctx | nindent 8 }}
    spec:
      restartPolicy: Never
      {{- include "service.podSpec" . | nindent 6 }}
      containers:
        - name: migrate
          image: {{ printf "%s@%s" $v.image.repository $v.image.digest | quote }}
          imagePullPolicy: IfNotPresent
          args: ["migrate"]
          env:
            - name: DATABASE_URL
              valueFrom:
                secretKeyRef:
                  name: {{ include "service.secretName" . | quote }}
                  key: DATABASE_URL
          resources:
            {{- toYaml .Values.migrate.resources | nindent 12 }}
          securityContext:
            {{- include "vilna-service.containerSecurityContext" . | nindent 12 }}
          volumeMounts:
            - name: tmp
              mountPath: /tmp
{{- end -}}
{{- end -}}

{{/* One Deployment per enabled worker: `service outbox-relay` and `service consume`. */}}
{{- define "service.workers" -}}
{{- $root := . -}}
{{- $v := index .Values "vilna-service" -}}
{{- $docs := list -}}
{{- range $key, $command := dict "consume" "consume" "outboxRelay" "outbox-relay" -}}
{{- $worker := get $root.Values.workers $key -}}
{{- if $worker.enabled -}}
{{- $args := dict "root" $root "name" (printf "%s-%s" $v.name $command) "command" $command "worker" $worker -}}
{{- $docs = append $docs (include "service.worker" $args) -}}
{{- end -}}
{{- end -}}
{{- join "\n---\n" $docs -}}
{{- end -}}

{{- define "service.worker" -}}
{{- $root := .root -}}
{{- $v := index $root.Values "vilna-service" -}}
{{- $ctx := merge (dict "root" $root) (include "service.context" . | fromYaml) -}}
apiVersion: apps/v1
kind: Deployment
metadata:
  name: {{ .name | quote }}
  namespace: {{ $root.Release.Namespace | quote }}
  labels:
    {{- include "vilna-service.labels" $ctx | nindent 4 }}
spec:
  replicas: {{ int .worker.replicas }}
  revisionHistoryLimit: 3
  selector:
    matchLabels:
      {{- include "vilna-service.selectorLabels" $ctx | nindent 6 }}
  template:
    metadata:
      labels:
        {{- include "vilna-service.podLabels" $ctx | nindent 8 }}
      annotations:
        checksum/config: {{ toJson $v.config | sha256sum | quote }}
    spec:
      terminationGracePeriodSeconds: {{ int $v.terminationGracePeriodSeconds }}
      {{- include "service.podSpec" $root | nindent 6 }}
        {{- /* The files the library mounts into the app, such as the Kafka CA. */}}
        {{- with $v.configFiles }}
        - name: config-files
          configMap:
            name: {{ $v.name | quote }}
            defaultMode: 292 # 0444
            items:
              {{- range . }}
              - key: {{ .key | quote }}
                path: {{ .key | quote }}
              {{- end }}
        {{- end }}
      containers:
        - name: {{ .command | quote }}
          image: {{ printf "%s@%s" $v.image.repository $v.image.digest | quote }}
          imagePullPolicy: IfNotPresent
          args: [{{ .command | quote }}]
          {{- if $v.metrics.enabled }}
          ports:
            - name: {{ $v.metrics.name | quote }}
              containerPort: {{ int $v.metrics.port }}
              protocol: TCP
          {{- end }}
          env:
            - name: WORKER_HEARTBEAT_FILE
              value: /tmp/worker-heartbeat
          envFrom:
            {{- if $root.Values.secretEnv.enabled }}
            - secretRef:
                name: {{ include "service.secretName" $root | quote }}
            {{- end }}
            - configMapRef:
                name: {{ $v.name | quote }}
          startupProbe:
            {{- include "service.heartbeat" (dict "period" 5 "failures" 30) | nindent 12 }}
          livenessProbe:
            {{- include "service.heartbeat" (dict "period" 10 "failures" 3) | nindent 12 }}
          resources:
            {{- toYaml .worker.resources | nindent 12 }}
          securityContext:
            {{- include "vilna-service.containerSecurityContext" $root | nindent 12 }}
          volumeMounts:
            - name: tmp
              mountPath: /tmp
            {{- range $v.configFiles }}
            - name: config-files
              mountPath: {{ .mountPath | quote }}
              subPath: {{ .key | quote }}
              readOnly: true
            {{- end }}
{{- end -}}

{{/* A worker has no probe port, so the binary reads its own heartbeat file. */}}
{{- define "service.heartbeat" -}}
exec:
  command: ["/app/service", "healthcheck", "--worker"]
periodSeconds: {{ int .period }}
timeoutSeconds: 3
failureThreshold: {{ int .failures }}
{{- end -}}
