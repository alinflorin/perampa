{{- define "perampa.name" -}}
{{- default .Chart.Name .Values.nameOverride | trunc 63 | trimSuffix "-" }}
{{- end }}

{{- define "perampa.labels" -}}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version | replace "+" "_" | trunc 63 | trimSuffix "-" }}
app.kubernetes.io/name: {{ include "perampa.name" . }}
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
{{- end }}

{{/* Selector labels: call with (dict "ctx" . "component" "app") */}}
{{- define "perampa.selectorLabels" -}}
app.kubernetes.io/name: {{ include "perampa.name" .ctx }}
app.kubernetes.io/instance: {{ .ctx.Release.Name }}
app.kubernetes.io/component: {{ .component }}
{{- end }}

{{/* Public base URL (no trailing slash). */}}
{{- define "perampa.baseUrl" -}}
https://{{ .Values.global.domain }}
{{- end }}

{{/* OIDC issuer: Rauthy is served natively under /auth/v1 on the same host. */}}
{{- define "perampa.issuer" -}}
{{ include "perampa.baseUrl" . }}/auth/v1
{{- end }}

{{/* Image reference: call with (dict "root" . "image" .Values.x.image) */}}
{{- define "perampa.image" -}}
{{- printf "%s:%s" .image.repository (default .root.Chart.AppVersion .image.tag) }}
{{- end }}

{{/* Name of the generated and kept Secret. */}}
{{- define "perampa.secretName" -}}
perampa-secrets
{{- end }}

{{/* Middleware annotation value for the Ingresses: call with (dict "ctx" . "name" "rate-limit-app") */}}
{{- define "perampa.middleware" -}}
{{ .ctx.Release.Namespace }}-{{ .name }}@kubernetescrd
{{- end }}

{{/* Keep a value already stored in the live Secret, otherwise use the generated default: (list $existingData "KEY" "default") */}}
{{- define "perampa.keep" -}}
{{- /* call with (list $existing "KEY" "generated-default") */ -}}
{{- $v := get (index . 0) (index . 1) | b64dec -}}
{{- if $v }}{{ $v }}{{ else }}{{ index . 2 }}{{ end -}}
{{- end }}

{{/* Annotations every Ingress of the chart carries. */}}
{{- define "perampa.ingressAnnotations" -}}
traefik.ingress.kubernetes.io/router.entrypoints: websecure
traefik.ingress.kubernetes.io/router.tls: "true"
{{- end }}
