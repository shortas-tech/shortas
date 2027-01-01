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

{{/* How the jobs reach the bucket of the backups. */}}
{{- define "shortas.backupStorage" -}}
- { name: BACKUPS_ENDPOINT, value: {{ .endpoint | quote }} }
- { name: BACKUPS_REGION, value: {{ .region | quote }} }
- { name: BACKUPS_BUCKET, value: {{ .bucket | quote }} }
- name: AWS_ACCESS_KEY_ID
  valueFrom: { secretKeyRef: { name: backups, key: AWS_ACCESS_KEY_ID } }
- name: AWS_SECRET_ACCESS_KEY
  valueFrom: { secretKeyRef: { name: backups, key: AWS_SECRET_ACCESS_KEY } }
{{- end }}
