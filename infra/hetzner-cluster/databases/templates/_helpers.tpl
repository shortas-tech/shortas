{{/* Memory is reserved in full, so that a database is the last to be stopped
     when memory is short. The processor is shared when it is idle. */}}
{{- define "shortas.resources" -}}
requests:
  cpu: {{ .cpu | quote }}
  memory: {{ .memory }}
limits:
  memory: {{ .memory }}
{{- end }}

{{/* Members of a cluster on different servers. Call with (dict "app" "nats" "spread" true). */}}
{{- define "shortas.spread" -}}
- maxSkew: 1
  topologyKey: kubernetes.io/hostname
  whenUnsatisfiable: {{ ternary "DoNotSchedule" "ScheduleAnyway" .spread }}
  labelSelector:
    matchLabels:
      app: {{ .app }}
{{- end }}
