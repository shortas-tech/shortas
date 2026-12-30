{{/* Memory up to the limit is only lent. The processor is shared when it is idle. */}}
{{- define "shortas.resources" -}}
requests:
  cpu: {{ .cpu | quote }}
  memory: {{ .memory }}
limits:
  memory: {{ .memoryLimit | default .memory }}
{{- end }}

{{/* Copies on different servers. Those of the previous release and servers that
     are down don't count. Call with (dict "app" "api" "spread" true). */}}
{{- define "shortas.spread" -}}
- maxSkew: 1
  topologyKey: kubernetes.io/hostname
  whenUnsatisfiable: {{ ternary "DoNotSchedule" "ScheduleAnyway" .spread }}
  nodeTaintsPolicy: Honor
  labelSelector:
    matchLabels:
      app: {{ .app }}
  matchLabelKeys: [pod-template-hash]
{{- end }}

{{- define "shortas.image" -}}
{{ .root.Values.image.registry }}/{{ .name }}:{{ required "Set image.tag to a commit" .root.Values.image.tag }}
{{- end }}

{{/* Variables from secrets come first, because the others may contain them as
     $(NAME). Call with (dict "secrets" {NAME: secret/key} "env" {NAME: value}). */}}
{{- define "shortas.env" -}}
{{- range $name, $source := .secrets }}
{{- $parts := splitList "/" $source }}
- name: {{ $name }}
  valueFrom: { secretKeyRef: { name: {{ index $parts 0 }}, key: {{ index $parts 1 }} } }
{{- end }}
{{- range $name, $value := .env }}
- { name: {{ $name }}, value: {{ $value | toString | quote }} }
{{- end }}
{{- end }}

{{/* Who may connect. "traefik" is the entry for our own names, "public" lists
     ports for anyone, such as the load balancers, and "copies" says that copies
     talk to each other. The monitoring may read metrics everywhere. */}}
{{- define "shortas.access" -}}
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata:
  name: {{ .name }}
spec:
  podSelector:
    matchLabels:
      app: {{ .name }}
  policyTypes: [Ingress]
  ingress:
    - from:
        - namespaceSelector:
            matchLabels: { kubernetes.io/metadata.name: monitoring }
    {{- $apps := without (.from | default list) "traefik" }}
    {{- if $apps }}
    - from:
        - podSelector:
            matchExpressions:
              - { key: app, operator: In, values: {{ toJson $apps }} }
      ports:
        - port: {{ .port }}
    {{- end }}
    {{- if .copies }}
    - from:
        - podSelector:
            matchLabels: { app: {{ .name }} }
    {{- end }}
    {{- if has "traefik" (.from | default list) }}
    - from:
        - namespaceSelector:
            matchLabels: { kubernetes.io/metadata.name: kube-system }
          podSelector:
            matchLabels: { app.kubernetes.io/name: traefik }
      ports:
        - port: {{ .port }}
    {{- end }}
    {{- with .public }}
    - ports:
        {{- range . }}
        - port: {{ . }}
        {{- end }}
    {{- end }}
{{- end }}
