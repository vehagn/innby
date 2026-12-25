{{- define "innby.name" -}}
{{- default .Chart.Name .Values.nameOverride | trunc 63 | trimSuffix "-" }}
{{- end }}

{{- define "innby.fullname" -}}
{{- if .Values.fullnameOverride }}
{{- .Values.fullnameOverride | trunc 63 | trimSuffix "-" }}
{{- else }}
{{- $name := default .Chart.Name .Values.nameOverride }}
{{- if contains $name .Release.Name }}
{{- .Release.Name | trunc 63 | trimSuffix "-" }}
{{- else }}
{{- printf "%s-%s" .Release.Name $name | trunc 63 | trimSuffix "-" }}
{{- end }}
{{- end }}
{{- end }}

{{/* The name of one workload's resources: innby-web, innby-admin, … */}}
{{- define "innby.component" -}}
{{- printf "%s-%s" (include "innby.fullname" .root) .component | trunc 63 | trimSuffix "-" }}
{{- end }}

{{- define "innby.selectorLabels" -}}
app.kubernetes.io/name: {{ include "innby.name" .root }}
app.kubernetes.io/instance: {{ .root.Release.Name }}
app.kubernetes.io/component: {{ .component }}
{{- end }}

{{- define "innby.labels" -}}
helm.sh/chart: {{ printf "%s-%s" .root.Chart.Name .root.Chart.Version | replace "+" "_" }}
{{ include "innby.selectorLabels" . }}
app.kubernetes.io/version: {{ .root.Chart.AppVersion | quote }}
app.kubernetes.io/part-of: innby
app.kubernetes.io/managed-by: {{ .root.Release.Service }}
{{- end }}

{{- define "innby.image" -}}
{{- $image := .Values.image }}
{{- if $image.digest }}
{{- printf "%s@%s" $image.repository $image.digest }}
{{- else }}
{{- printf "%s:%s" $image.repository (default (printf "v%s" .Chart.AppVersion) $image.tag) }}
{{- end }}
{{- end }}

{{- define "innby.siteUrl" -}}
{{- $url := required "siteUrl: where guests reach the site, e.g. https://fest.example.com" .Values.siteUrl }}
{{- if not (regexMatch "^https?://[^/?#]+/?$" $url) }}
{{- fail (printf "siteUrl: expected an origin like https://fest.example.com, got %q" $url) }}
{{- end }}
{{- trimSuffix "/" $url }}
{{- end }}

{{- define "innby.adminUrl" -}}
{{- $url := default (printf "%s/admin" (include "innby.siteUrl" .)) .Values.admin.url }}
{{- if not (regexMatch "^https?://[^/?#]+(/[^?#]*)?$" $url) }}
{{- fail (printf "admin.url: expected e.g. https://admin.example.com or https://example.com/admin, got %q" $url) }}
{{- end }}
{{- trimSuffix "/" $url }}
{{- end }}

{{/* The admin UI's path, "/" on a hostname of its own. */}}
{{- define "innby.adminPath" -}}
{{- default "/" (urlParse (include "innby.adminUrl" .)).path }}
{{- end }}

{{- define "innby.secretName" -}}
{{- default (include "innby.fullname" .) .Values.secrets.existingSecret }}
{{- end }}

{{/* An environment variable from the Secret, by its key. */}}
{{- define "innby.secretEnv" -}}
- name: {{ .key }}
  valueFrom:
    secretKeyRef:
      name: {{ include "innby.secretName" .root }}
      key: {{ .key }}
      {{- if .optional }}
      optional: true
      {{- end }}
{{- end }}

{{/* The CloudNativePG cluster Innby uses; empty without one. */}}
{{- define "innby.cnpgCluster" -}}
{{- .Values.database.cnpg.cluster }}
{{- end }}

{{- define "innby.databaseEnv" -}}
{{- $db := .Values.database }}
{{- $cluster := include "innby.cnpgCluster" . }}
{{- $ways := 0 }}
{{- range (list $cluster $db.existingSecret $db.url) }}{{ if . }}{{ $ways = add1 $ways }}{{ end }}{{ end }}
{{- if gt $ways 1 }}
{{- fail "database: use one of cnpg, existingSecret and url" }}
{{- end }}
- name: DATABASE_URL
  valueFrom:
    secretKeyRef:
      {{- if $cluster }}
      # Made by the CloudNativePG operator.
      name: {{ $cluster }}-app
      key: uri
      {{- else if $db.existingSecret }}
      name: {{ $db.existingSecret }}
      key: {{ $db.existingSecretKey }}
      {{- else if $db.url }}
      name: {{ include "innby.fullname" . }}
      key: DATABASE_URL
      {{- else }}
      {{- fail "database: set cnpg.cluster, existingSecret (a Secret with a postgres:// URL) or url" }}
      {{- end }}
{{- end }}

{{/* What every pod has: no API token, the security context and the scheduling. */}}
{{- define "innby.podSpec" -}}
automountServiceAccountToken: false
{{- with .Values.imagePullSecrets }}
imagePullSecrets:
  {{- toYaml . | nindent 2 }}
{{- end }}
securityContext:
  {{- toYaml .Values.podSecurityContext | nindent 2 }}
{{- with .Values.nodeSelector }}
nodeSelector:
  {{- toYaml . | nindent 2 }}
{{- end }}
{{- with .Values.tolerations }}
tolerations:
  {{- toYaml . | nindent 2 }}
{{- end }}
{{- with .Values.affinity }}
affinity:
  {{- toYaml . | nindent 2 }}
{{- end }}
{{- end }}

{{/* What every pod's metadata has, with checksums so new settings roll the pods. */}}
{{- define "innby.podMetadata" -}}
labels:
  {{- include "innby.labels" . | nindent 2 }}
  {{- with .root.Values.podLabels }}
  {{- toYaml . | nindent 2 }}
  {{- end }}
annotations:
  checksum/config: {{ include (print .root.Template.BasePath "/configmap.yaml") .root | sha256sum }}
  checksum/secret: {{ include (print .root.Template.BasePath "/secret.yaml") .root | sha256sum }}
  {{- with .root.Values.podAnnotations }}
  {{- toYaml . | nindent 2 }}
  {{- end }}
{{- end }}

{{/* The parts of a container every workload shares. */}}
{{- define "innby.container" -}}
image: {{ include "innby.image" . }}
imagePullPolicy: {{ .Values.image.pullPolicy }}
envFrom:
  - configMapRef:
      name: {{ include "innby.fullname" . }}
securityContext:
  {{- toYaml .Values.securityContext | nindent 2 }}
{{- end }}

{{/* Egress most workloads need: DNS, and Postgres. */}}
{{- define "innby.egressBasics" -}}
- ports:
    - { port: 53, protocol: UDP }
    - { port: 53, protocol: TCP }
{{- $cluster := include "innby.cnpgCluster" . }}
- {{- if .Values.networkPolicy.databasePeers }}
  to:
    {{- toYaml .Values.networkPolicy.databasePeers | nindent 4 }}
  {{- else if $cluster }}
  to:
    - podSelector:
        matchLabels: { cnpg.io/cluster: {{ $cluster }} }
  {{- end }}
  ports:
    - { port: {{ .Values.networkPolicy.databasePort }}, protocol: TCP }
{{- end }}

{{/* The OIDC provider's port, from its issuer URL. */}}
{{- define "innby.oidcPort" -}}
{{- (include "innby.hostPort" (dict "url" .Values.oidc.issuer "defaults" (dict "https" "443" "http" "80")) | fromJson).port }}
{{- end }}

{{/* A URL's host and port, with the scheme's port when it names none. */}}
{{- define "innby.hostPort" -}}
{{- $url := urlParse .url }}
{{- $port := regexFind ":[0-9]+$" $url.host | trimPrefix ":" }}
{{- dict "host" $url.hostname "port" (default (get .defaults $url.scheme) $port) | toJson }}
{{- end }}

{{/* Cilium egress most workloads need: DNS (read for the FQDN rules), and Postgres. */}}
{{- define "innby.ciliumEgressBasics" -}}
{{- $policy := .Values.ciliumNetworkPolicy -}}
- toEndpoints:
    {{- toYaml $policy.dnsEndpoints | nindent 4 }}
  toPorts:
    - ports: [{ port: "53", protocol: ANY }]
      rules: { dns: [{ matchPattern: "*" }] }
{{- $cluster := include "innby.cnpgCluster" . }}
- {{- if $policy.databaseEndpoints }}
  toEndpoints:
    {{- toYaml $policy.databaseEndpoints | nindent 4 }}
  {{- else if $cluster }}
  toEndpoints:
    - matchLabels: { cnpg.io/cluster: {{ $cluster }} }
  {{- end }}
  toPorts:
    - ports: [{ port: {{ $policy.databasePort | quote }}, protocol: TCP }]
{{- end }}

{{/* Cilium ingress for the site or the admin UI, on its port. */}}
{{- define "innby.ciliumIngress" -}}
- {{- with .entities }}
  fromEntities:
    {{- toYaml . | nindent 4 }}
  {{- end }}
  {{- with .endpoints }}
  fromEndpoints:
    {{- toYaml . | nindent 4 }}
  {{- end }}
  toPorts:
    - ports: [{ port: {{ .port | quote }}, protocol: TCP }]
{{- end }}

{{/* Whether the site opens its internal port for games' servers. */}}
{{- define "innby.gamesInternal" -}}
{{- if or .Values.games.enabled .Values.games.internal.enabled .Values.arena.enabled }}true{{ end }}
{{- end }}

{{/* INNBY_GAMES: extraConfig's, or the example games when they're on, and Arena before
them when it is. */}}
{{- define "innby.gamesList" -}}
{{- $list := .Values.extraConfig.INNBY_GAMES }}
{{- if and (not $list) .Values.games.enabled }}
{{- $list = required "games.list: the games guests are offered" .Values.games.list }}
{{- end }}
{{- $arena := ternary "arena:points:server:Arena" "" .Values.arena.enabled }}
{{- list $arena $list | compact | join "; " }}
{{- end }}

{{/* Where guests reach Arena, which its own chart makes the route to. */}}
{{- define "innby.arenaUrl" -}}
{{- $url := required "arena.url: where guests reach Arena, a hostname of its own, e.g. https://arena.example.com" .Values.arena.url }}
{{- if eq (urlParse $url).host (urlParse (include "innby.siteUrl" .)).host }}
{{- fail "arena.url: Arena needs a hostname of its own; on the site's, a game could read guests' links" }}
{{- end }}
{{- if and (or .Values.nameOverride .Values.fullnameOverride) (not .Values.arena.internalUrl) }}
{{- fail (printf "arena.internalUrl: with Innby's names overridden, say where its internal API is: http://%s:8083" (include "innby.component" (dict "root" . "component" "internal"))) }}
{{- end }}
{{- $url }}
{{- end }}

{{/* The pods that may send scores, as a list of selectors: the chart's games, Arena, and
those named. */}}
{{- define "innby.gamesPods" -}}
{{- if .Values.arena.enabled }}
- matchLabels:
    app.kubernetes.io/name: innby-arena
    app.kubernetes.io/instance: {{ .Release.Name }}
{{- end }}
{{- if .Values.games.enabled }}
- matchLabels:
    {{- include "innby.selectorLabels" (dict "root" . "component" "games") | nindent 4 }}
{{- end }}
{{- with .Values.games.internal.podLabels }}
- matchLabels:
    {{- toYaml . | nindent 4 }}
{{- else }}
{{- if .Values.games.internal.enabled }}
{{- fail "games.internal.podLabels: name the labels of the games' servers' pods, which alone may send scores" }}
{{- end }}
{{- end }}
{{- end }}

{{/* Where guests reach the games: an origin of its own, never the site's. */}}
{{- define "innby.gamesUrl" -}}
{{- $url := required "games.url: where guests reach the games, a hostname of its own, e.g. https://games.example.com" .Values.games.url }}
{{- if not (regexMatch "^https?://[^/?#]+(/[^?#]*)?$" $url) }}
{{- fail (printf "games.url: expected e.g. https://games.example.com, got %q" $url) }}
{{- end }}
{{- if eq (urlParse $url).host (urlParse (include "innby.siteUrl" .)).host }}
{{- fail "games.url: the games need a hostname of their own; on the site's, a game could read guests' links" }}
{{- end }}
{{- trimSuffix "/" $url }}
{{- end }}

{{- define "innby.gamesImage" -}}
{{- $image := .Values.games.image }}
{{- if $image.digest }}
{{- printf "%s@%s" $image.repository $image.digest }}
{{- else }}
{{- printf "%s:%s" $image.repository (default (default (printf "v%s" .Chart.AppVersion) .Values.image.tag) $image.tag) }}
{{- end }}
{{- end }}

{{/* An init container that works games' keys out from the link key, as `innby game-key`
does, into the volume `keys`: a file for each, named by its game's id. It alone gets the
link key, never the game's own container. Of the `game` named, or else those at games.url. */}}
{{- define "innby.gameKeysInit" -}}
- name: game-keys
  {{- include "innby.container" .root | nindent 2 }}
  args: [game-key, --dir, /keys{{ with .game }}, {{ . }}{{ end }}]
  env:
    {{- include "innby.secretEnv" (dict "root" .root "key" "INNBY_LINK_KEY") | nindent 4 }}
  volumeMounts:
    - { name: keys, mountPath: /keys }
  resources:
    {{- toYaml .root.Values.web.resources | nindent 4 }}
{{- end }}

{{/* The Secret with the games' keys, when they're given rather than worked out. */}}
{{- define "innby.gamesKeysSecret" -}}
{{- default (include "innby.component" (dict "root" . "component" "games")) .Values.games.keys.existingSecret }}
{{- end }}

{{/* The metrics' port in a container's ports, when they're on. */}}
{{- define "innby.metricsPort" -}}
{{- if .Values.metrics.enabled -}}
# Anonymous metrics for Prometheus; see metrics.
- name: metrics
  containerPort: {{ .Values.metrics.port }}
{{- end }}
{{- end }}

{{/* Whether to make a kind of the Prometheus Operator's: when it's enabled, or, when that's
     auto, when there are metrics and the cluster has the kind. */}}
{{- define "innby.makesOperatorKind" -}}
{{- if eq (toString .enabled) "auto" -}}
{{- if and .root.Values.metrics.enabled (.root.Capabilities.APIVersions.Has (printf "monitoring.coreos.com/v1/%s" .kind)) -}}
true
{{- end -}}
{{- else if .enabled -}}
true
{{- end -}}
{{- end }}

{{/* NetworkPolicy ingress to the metrics' port, from networkPolicy.metricsFrom. */}}
{{- define "innby.metricsIngress" -}}
{{- if .Values.metrics.enabled -}}
# Prometheus, scraping the metrics.
- {{- with .Values.networkPolicy.metricsFrom }}
  from:
    {{- toYaml . | nindent 4 }}
  {{- end }}
  ports:
    - { port: {{ .Values.metrics.port }}, protocol: TCP }
{{- end }}
{{- end }}

{{/* The same for Cilium: from ciliumNetworkPolicy.metricsFromEndpoints, or the cluster. */}}
{{- define "innby.ciliumMetricsIngress" -}}
{{- if .Values.metrics.enabled -}}
{{- $endpoints := .Values.ciliumNetworkPolicy.metricsFromEndpoints -}}
# Prometheus, scraping the metrics.
{{ include "innby.ciliumIngress" (dict "entities" (ternary (list "cluster") list (empty $endpoints)) "endpoints" $endpoints "port" .Values.metrics.port) }}
{{- end }}
{{- end }}
