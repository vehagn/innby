set dotenv-load

target_dir := env("CARGO_TARGET_DIR", justfile_directory() / "target")
image := env("INNBY_IMAGE", "ghcr.io/vehagn/innby")
revision := `git rev-parse HEAD 2>/dev/null || echo unknown`
# Where `just image` writes the OCI image layout; inside the workspace, so the host sees it.
oci_dir := justfile_directory() / "target/oci"
# The container engine for `just up` and `just dev`, e.g. ENGINE=podman. Any Compose
# implementation works, e.g. COMPOSE=docker-compose.
engine := env("ENGINE", "docker")
compose := env("COMPOSE", engine + " compose")
dev_compose := compose + " --file .devcontainer/compose.yaml --file .devcontainer/compose.ports.yaml"

[private]
default:
    @just --list

# Starts the dev container with Postgres, Mailpit and your Vim settings, and opens a
# shell in it. `just dev down` stops it, keeping its database and build cache. With
# INNBY_DEV_KUBE set, here or in .env, your ~/.kube/config is there too, for `just seal`.
[doc("Open a shell in the dev container; `just dev down` stops it")]
[group("dev")]
dev command="up":
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{ command }}" in
      up) ;;
      down) exec {{ dev_compose }} down ;;
      *) echo "just dev [up|down]" >&2; exit 1 ;;
    esac
    test -f .env || cp .env.example .env
    # Your Vim and Neovim settings, read-only, but only those you have: Docker would
    # create the missing ones on the host as empty folders.
    mounts=()
    for config in .vimrc .vim .config/nvim; do
      if [[ -e "$HOME/$config" ]]; then mounts+=("\"$HOME/$config:/home/dev/$config:ro\""); fi
    done
    # The keys to your cluster only when asked for: every build script and dependency run
    # in there could read them, and nothing but `just seal` needs them.
    if [[ -n "${INNBY_DEV_KUBE:-}" ]]; then
      test -f "$HOME/.kube/config" || { echo "INNBY_DEV_KUBE is set, but there's no ~/.kube/config" >&2; exit 1; }
      mounts+=("\"$HOME/.kube/config:/home/dev/.kube/config:ro\"")
    fi
    mkdir -p target
    editor=target/compose.editor.yaml
    printf 'services:\n  dev:\n    volumes: [%s]\n' "$(IFS=,; echo "${mounts[*]-}")" > "$editor"
    {{ dev_compose }} --file "$editor" up --detach --build --wait
    {{ dev_compose }} exec dev zsh

# Site :8080, admin :8081, games :8082, mail :8025. In the dev container it serves this
# checkout, with settings from .env and, for the rest, .env.example; on the host it runs
# the published image with compose.yaml. `just up v1.0.0` runs a given tag, or the one
# `just image` wrote, and `just up janitor` applies the local copy's retention rules once.
[doc("Serve this checkout, or on the host run the published image")]
[group("dev")]
up tag="latest":
    #!/usr/bin/env bash
    set -euo pipefail
    urls="http://localhost:8080  http://localhost:8081  http://localhost:8025"
    if [[ -n "${INNBY_DEVCONTAINER:-}" ]]; then
      urls="http://localhost:8080  http://localhost:8081  http://localhost:8082  http://localhost:8025"
      # In the dev container, which has no container engine: serve this checkout instead,
      # on the ports `just dev` publishes. Ctrl-C stops it.
      echo "$urls"
      exec just run
    fi
    if [[ "{{ tag }}" == janitor ]]; then
      exec {{ compose }} run --rm janitor
    fi
    # The tag `just image` last wrote in the dev container is loaded from there.
    built=$(sed -n 's/.*"org.opencontainers.image.ref.name":"\([^"]*\)".*/\1/p' \
      "{{ oci_dir }}/index.json" 2>/dev/null || true)
    if [[ "$built" == "{{ tag }}" ]]; then
      {{ engine }} load --input "{{ oci_dir }}.tar"
    fi
    INNBY_TAG={{ tag }} {{ compose }} up --detach --pull missing
    echo "$urls"

# `down --volumes` deletes the database too.
[doc("Stop the local copy, keeping its database")]
[group("dev")]
down:
    {{ compose }} down

# Database tests get a throwaway database each.
[doc("Run all tests")]
[group("dev")]
test: migrate games
    cargo test --locked
    for manifest in games/*/Cargo.toml; do cargo test --quiet --locked --manifest-path "$manifest" --target-dir "{{ target_dir }}"; done
    node --test games/test/*.test.js

[doc("Check formatting, lints, the offline query data and dependencies")]
[group("dev")]
lint:
    bash -n scripts/image.sh
    bash -n scripts/games-image.sh
    bash -n scripts/lib/oci.sh
    cargo fmt --check
    cargo clippy --locked --all-targets -- -D warnings
    for manifest in games/*/Cargo.toml; do \
      cargo fmt --check --manifest-path "$manifest" && \
      cargo clippy --quiet --locked --all-targets --manifest-path "$manifest" --target-dir "{{ target_dir }}" -- -D warnings; \
    done
    cargo sqlx prepare --check -- --all-targets
    cargo deny check

# Lints the chart and renders it with each values file in charts/innby/ci, checking the
# manifests against the Kubernetes schemas (and the Gateway API's, from the CRDs
# catalog). Settings that can't work must stop the render.
# Benchmarks the static musl release binary the images ship, built for this machine, or
# the one given: every page under load against an event of 1500 guests, failing if a
# page answers wrongly or a process passes its memory budget. See bench/run.sh; CI runs
# it on every release.
[doc("Benchmark a release build; results in target/bench/results.md")]
[group("dev")]
bench binary="":
    #!/usr/bin/env bash
    set -euo pipefail
    binary="{{ binary }}"
    if [[ -z "$binary" ]]; then
      target="$(uname -m)-unknown-linux-musl"
      SQLX_OFFLINE=true cargo zigbuild --locked --release --target "$target"
      binary="{{ target_dir }}/$target/release/innby"
    fi
    bench/run.sh "$binary"

[doc("Lint and render the Helm chart, and check its manifests")]
[group("dev")]
chart:
    #!/usr/bin/env bash
    set -euo pipefail
    chart=charts/innby
    # Arena's chart, as Chart.lock has it.
    helm dependency build "$chart" >/dev/null
    for values in "$chart"/ci/*.yaml; do
      helm lint --strict --quiet "$chart" --values "$values"
      helm template innby "$chart" --values "$values" \
        | kubeconform -strict -summary -kubernetes-version 1.35.0 \
            -schema-location default \
            -schema-location 'https://raw.githubusercontent.com/datreeio/CRDs-catalog/main/{{{{.Group}}/{{{{.ResourceKind}}_{{{{.ResourceAPIVersion}}.json'
    done
    fails() {
      if helm template innby "$chart" --values "$chart/ci/minimal-values.yaml" "$@" >/dev/null 2>&1; then
        echo "expected the chart to refuse: $*" >&2
        exit 1
      fi
    }
    fails --set siteUrl=fest.example.com
    fails --set admin.url=https://example.com/?admin
    fails --set secrets.adminPasswordHash=
    fails --set secrets.linkKey=
    fails --set database.url=
    fails --set mailer.smtpUrl=
    fails --set httpRoute.enabled=true
    fails --set oidc.issuer=https://auth.example.com
    fails --set extraConfig.HOME=/tmp
    fails --set adminn.enabled=false
    fails --set ciliumNetworkPolicy.enabled=true --set ciliumNetworkPolicy.ingressFromEntities=null
    fails --set database.cnpg.cluster=innby-postgres
    fails --set ciliumNetworkPolicy.enabled=true --set ciliumNetworkPolicy.cnpg.enabled=true
    fails --set database.cnpg.cluster=innby-postgres --set database.existingSecret=db
    fails --set games.internal.enabled=true --set networkPolicy.enabled=true
    fails --set games.enabled=true
    fails --set metrics.enabled=false --set metrics.serviceMonitor.enabled=true
    fails --set metrics.enabled=false --set metrics.prometheusRule.enabled=true
    fails --set metrics.enabled=false --set metrics.grafanaDashboard.enabled=true
    fails --set metrics.grafanaDashboard.enabled=true
    fails --set metrics.prometheusRule.enabled=yes-please
    fails --set games.enabled=true --set games.url=https://fest.example.com/games
    fails --set games.internal.enabled=true --set ciliumNetworkPolicy.enabled=true \
      --set ciliumNetworkPolicy.ingressFromEntities[0]=ingress
    arena=(--set arena.enabled=true)
    fails "${arena[@]}"
    fails "${arena[@]}" --set arena.url=https://fest.example.com
    fails "${arena[@]}" --set arena.url=https://arena.example.com --set fullnameOverride=party
    echo "The chart refuses the settings that can't work."
    # The site's policy lets in the chart's own games, Arena and those named.
    let_in="$(helm template innby "$chart" --values "$chart/ci/everything-values.yaml" \
      --show-only templates/networkpolicy.yaml | sed -n '/sending scores/,/port: 8083/p')"
    for pods in "component: games" "name: innby-arena" "name: more-games"; do
      [[ "$let_in" == *"$pods"* ]] || { echo "expected the site to let in $pods" >&2; exit 1; }
    done
    # Games' keys are worked out where none are given, and only the init containers that do
    # it get the link key, which signs every guest's link.
    keys() {
      helm template innby "$chart" --values "$chart/ci/minimal-values.yaml" \
        --set games.enabled=true --set games.url=https://games.example.com \
        --set arena.enabled=true --set arena.url=https://arena.example.com "$@" \
        --show-only templates/games.yaml --show-only templates/arena.yaml
    }
    link_keys() { grep -c 'key: INNBY_LINK_KEY' || true; }
    [[ "$(keys | sed -n '/^      initContainers:/,/^      containers:/p' | link_keys)" == 2 ]] \
      || { echo "expected an init container with the link key for the games, and one for Arena" >&2; exit 1; }
    [[ "$(keys | sed '/^      initContainers:/,/^      containers:/d' | link_keys)" == 0 ]] \
      || { echo "expected no game to get the link key" >&2; exit 1; }
    given="$(keys --set games.keys.existingSecret=keys --set arena.key.existingSecret=keys)"
    [[ "$given" != *initContainers* && "$(grep -c 'name: keys$' <<< "$given")" == 2 ]] \
      || { echo "expected the keys given to be used, and none worked out" >&2; exit 1; }
    echo "The chart works out the games' keys that aren't given, and keeps the link key from the games."
    operator() {
      local expected="$1"
      shift
      local kinds
      kinds="$(helm template innby "$chart" --values "$chart/ci/minimal-values.yaml" "$@" \
        | grep -cE '^kind: (ServiceMonitor|PrometheusRule)$' || true)"
      if [[ "$kinds" != "$expected" ]]; then
        echo "expected $expected of the Prometheus Operator's kinds, not $kinds: $*" >&2
        exit 1
      fi
    }
    crds=(--api-versions monitoring.coreos.com/v1/ServiceMonitor
      --api-versions monitoring.coreos.com/v1/PrometheusRule)
    operator 0
    operator 2 "${crds[@]}"
    operator 0 "${crds[@]}" --set metrics.enabled=false
    operator 1 "${crds[@]}" --set metrics.prometheusRule.enabled=false
    operator 2 --set metrics.serviceMonitor.enabled=true --set metrics.prometheusRule.enabled=true
    echo "The chart makes the alert and the ServiceMonitor where the cluster has their kinds."
    # Kustomize, from 5.8 on, leaves it to a chart to say what namespace its resources are
    # in, and one that doesn't say lands wherever Argo CD puts the rest. Arena's chart is
    # for its own repository to check.
    for values in "$chart"/ci/*.yaml; do
      adrift="$(helm template innby "$chart" --namespace party --values "$values" "${crds[@]}" \
        | perl -0777 -ne 'for (split /^---\n/m) {
            next unless m{^# Source: innby/templates/(\S+)}m;
            print " $1" unless /^metadata:\n  name: .*\n  namespace: "party"$/m;
          }')"
      [[ -z "$adrift" ]] || { echo "expected the release's namespace, with $values, in:$adrift" >&2; exit 1; }
    done
    echo "The chart's resources are all in the release's namespace."

# `just db prepare` regenerates the offline query data in .sqlx/, which is committed.
# `just db reset` drops the dev database and builds it again from the migrations.
# `just db seed` loads the sample in seed/sample.sql, replacing an earlier copy of it and
# leaving everything else be; `just db fresh` is a reset and a seed. `just db new NAME`
# starts the next migration, numbered after the last, as migrations/NNNN_NAME.sql.
[doc("Open psql on the dev database; `just db prepare` updates .sqlx/, `reset` rebuilds it, `seed` loads sample data, `fresh` does both, `new NAME` starts a migration")]
[group("dev")]
db command="psql" name="":
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{ command }}" in
      psql) sqlx migrate run; exec psql "$DATABASE_URL" ;;
      prepare) sqlx migrate run; exec cargo sqlx prepare -- --all-targets ;;
      reset) exec sqlx database reset -y ;;
      seed) sqlx migrate run; exec psql "$DATABASE_URL" -v ON_ERROR_STOP=1 --single-transaction -q -f seed/sample.sql ;;
      fresh) sqlx database reset -y; exec psql "$DATABASE_URL" -v ON_ERROR_STOP=1 --single-transaction -q -f seed/sample.sql ;;
      new)
        if [[ ! "{{ name }}" =~ ^[a-z][a-z0-9_]*$ ]]; then
          echo "just db new NAME, with NAME in snake_case, as add_guest_notes" >&2; exit 1
        fi
        last=$(ls migrations | sed -n 's/^\([0-9]\{4\}\)_.*\.sql$/\1/p' | sort | tail -n 1)
        file=$(printf 'migrations/%04d_%s.sql' $((10#$last + 1)) "{{ name }}")
        printf -- '-- What this changes, and why.\n\n' > "$file"
        echo "$file: add its checksum to src/db/mod.rs once it's done (just test says what)" ;;
      *) echo "just db [psql|prepare|reset|seed|fresh|new NAME]" >&2; exit 1 ;;
    esac

# Draws the icon's other forms from static/favicon.svg, which is the one to change: the
# .ico browsers ask for unprompted (16, 32 and 48 pixels), and the PNG an iPhone puts on
# its home screen, square and opaque, since iOS rounds the corners itself. Both are
# committed, so a build needs no ImageMagick.
[doc("Draw static/favicon.ico and static/apple-touch-icon.png from static/favicon.svg")]
[group("dev")]
icons:
    #!/usr/bin/env bash
    set -euo pipefail
    cd static
    magick -background none -density 1200 favicon.svg -define icon:auto-resize=48,32,16 favicon.ico
    sed 's/ rx="7"//' favicon.svg | magick -density 1200 svg:- -resize 180x180 \
      -alpha remove -strip PNG24:apple-touch-icon.png

# E.g. `just innby invite "Kari & Ola" 2`, `just innby janitor`, or `just innby
# hash-password`, which asks for the password without echoing it.
[doc("Run an innby command against the dev database")]
[group("dev")]
[positional-arguments]
innby *args:
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ "${1:-}" == hash-password ]]; then
      read -rsp "Password: " password
      echo >&2
      printf %s "$password" | cargo run --quiet -- hash-password
      exit
    fi
    sqlx migrate run
    exec cargo run --quiet -- "$@"

# Bumps Cargo.toml and the chart if needed, tags v<version> (signed) and pushes. The
# tag's message holds the release's notes: the changes since the last release, a line a
# commit, opened in your editor to tidy. CI then builds and publishes the image and the
# chart, benchmarks the release's binary, and makes the GitHub release from the notes
# and the benchmark's results.
[doc("Release a version, e.g. `just release 0.3.0`")]
[group("release")]
release version:
    #!/usr/bin/env bash
    set -euo pipefail
    version="{{ trim_start_match(version, "v") }}"
    tag="v$version"
    [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] \
      || { echo "not a version: $version (want e.g. 0.2.0)" >&2; exit 1; }
    [[ "$(git branch --show-current)" == main ]] || { echo "check out main first" >&2; exit 1; }
    [[ -z "$(git status --porcelain)" ]] || { echo "commit or stash your changes first" >&2; exit 1; }
    git fetch --quiet --tags origin main
    git merge-base --is-ancestor origin/main HEAD || { echo "main is behind origin/main" >&2; exit 1; }
    ! git rev-parse --quiet --verify "refs/tags/$tag" >/dev/null || { echo "$tag already exists" >&2; exit 1; }
    current=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n1)
    if [[ "$current" != "$version" ]]; then
      perl -pi -e 's/^version = "[^"]*"/version = "'"$version"'"/ if /^version = / && !$done++' Cargo.toml
      perl -0pi -e 's/(name = "innby"\nversion = )"[^"]*"/$1"'"$version"'"/' Cargo.lock
      # The chart is released with the app, under the same version.
      perl -pi -e 's/^version: .*/version: '"$version"'/; s/^appVersion: .*/appVersion: "'"$version"'"/' charts/innby/Chart.yaml
      # And the version the guides say to install.
      perl -pi -e 's/^(    version: ).*/${1}'"$version"'/' deploy/kustomization.yaml
      perl -pi -e 's/(--version )\d\S*/${1}'"$version"'/' charts/innby/README.md
      git commit --quiet --message "Release $tag" -- Cargo.toml Cargo.lock \
        charts/innby/Chart.yaml charts/innby/README.md deploy/kustomization.yaml
      echo "Bumped $current → $version"
    fi
    # The notes: what changed since the last release, oldest first, without the
    # commits that only bumped a version.
    notes=$(mktemp) && trap 'rm -f "$notes"' EXIT
    previous=$(git describe --tags --abbrev=0 --match 'v*' 2>/dev/null || true)
    {
      echo "Innby $version"
      echo
      echo "## Changes${previous:+ since $previous}"
      echo
      git log --reverse --no-merges --format='- %s' ${previous:+"$previous.."}HEAD \
        | grep -v '^- Release v' || echo "- Nothing but the version."
    } > "$notes"
    # `--edit` opens them to tidy; `--cleanup=verbatim` keeps the headings, which start
    # with the # git would take for a comment.
    git tag --sign --edit --cleanup=verbatim --file "$notes" "$tag"
    git --no-pager log --oneline --decorate -1
    read -rp "Push main and $tag to origin? [y/N] " answer
    if [[ "$answer" == [yY] ]]; then
      git push --atomic origin main "$tag"
      repo=$(git remote get-url origin | sed -E 's#^(git@github\.com:|https://github\.com/)##; s#\.git$##')
      echo "CI now builds, benchmarks and publishes it:"
      echo "  https://github.com/$repo/actions"
      echo "  https://github.com/$repo/releases/tag/$tag (once CI is done)"
    else
      echo "Not pushed. Later: git push --atomic origin main $tag"
    fi

# Writes the amd64 and arm64 images as one OCI image index to target/oci, as plain files
# with no build tool. `just up <tag>` on the host loads and runs it.
[doc("Build the images into target/oci")]
[group("release")]
image tag="dev": build (pack tag)

# Packs the binaries `just build` has left in the target directory; CI does this with
# those it built on a runner for each architecture
[private]
pack tag="dev":
    @bash scripts/image.sh "{{ tag }}" "{{ image }}" "{{ revision }}" "{{ oci_dir }}" "{{ target_dir }}"

[doc("Seal deploy/secrets.env with the cluster's key into deploy/sealed-secrets.yaml")]
[group("release")]
seal:
    @test -z "${INNBY_DEVCONTAINER:-}" || test -f "$HOME/.kube/config" || \
      { echo "The dev container has no ~/.kube/config: on the host, INNBY_DEV_KUBE=1 just dev" >&2; exit 1; }
    kubectl create secret generic innby --namespace innby \
      --from-env-file=deploy/secrets.env --dry-run=client --output=yaml \
      | kubeseal --controller-namespace sealed-secrets \
          --controller-name sealed-secrets-controller --format yaml \
      > deploy/sealed-secrets.yaml
    @echo "deploy/sealed-secrets.yaml: add it to deploy/kustomization.yaml"

# Run the site (:8080), the admin UI (:8081), the mailer and the example games (:8082) from this checkout (reads .env, then .env.example)
[private]
run: migrate games
    #!/usr/bin/env bash
    set -euo pipefail
    # What neither your shell nor .env sets comes from .env.example, as with Compose on
    # the host, so a new setting works before your .env has it.
    while IFS= read -r -d '' setting; do
      name=${setting%%=*}
      [[ -n "${!name+set}" ]] || export "$setting"
    done < <(env -i bash -c 'set -a; . ./.env.example; env -0')
    # A database with no events gets the sample, and with it the event the helper user
    # in .env.example may see.
    if [[ "$(psql "$DATABASE_URL" -tAc 'select count(*) from event')" == 0 ]]; then
      just db seed
    fi
    cargo build --quiet
    trap 'kill 0' EXIT
    # Metrics on a port each, as they'd be in their own pods (curl them in the container).
    INNBY_METRICS_LISTEN=0.0.0.0:9091 cargo run --quiet -- admin &
    INNBY_METRICS_LISTEN=0.0.0.0:9092 cargo run --quiet -- mailer &
    # The example games, on an origin of their own, as docs/games.md says they must be,
    # each game with a server given its key.
    for game in $(tr ';' '\n' <<< "${INNBY_GAMES:-}" | grep ':server:' | cut -d: -f1 | tr -d ' '); do
      export "INNBY_GAME_KEY_$(tr 'a-z-' 'A-Z_' <<< "$game")=$(cargo run --quiet -- game-key "$game")"
    done
    INNBY_URL="${INNBY_BASE_URL:-}" node games/serve.js &
    INNBY_METRICS_LISTEN=0.0.0.0:9090 cargo run --quiet -- serve

# Builds the example games written in Rust (games/*/Cargo.toml) to WebAssembly, beside
# their pages, where games/serve.js finds them
[private]
games:
    #!/usr/bin/env bash
    set -euo pipefail
    for manifest in games/*/Cargo.toml; do
      dir=$(dirname "$manifest")
      name=$(basename "$dir")
      # Into the repository's target directory, not the game's own workspace's.
      cargo build --quiet --locked --release --target wasm32-unknown-unknown \
        --manifest-path "$manifest" --target-dir "{{ target_dir }}"
      cp "{{ target_dir }}/wasm32-unknown-unknown/release/$name.wasm" "$dir/$name.wasm"
    done

# Apply the migrations to $DATABASE_URL (the query macros check against it at compile time)
[private]
migrate:
    sqlx migrate run

# Build static musl release binaries (offline, from .sqlx/), for amd64 and arm64 or the
# targets given
[private]
build *targets="x86_64-unknown-linux-musl aarch64-unknown-linux-musl":
    SQLX_OFFLINE=true cargo zigbuild --locked --release {{ prepend("--target ", targets) }}

# The example games' image: games/, with the Rust games built, on Google's distroless
# Node.js, as its own layer. Like Innby's, no Containerfile or build tool: skopeo fetches
# the base for each architecture, and jq adds the layer to its manifests.
games_image := env("INNBY_GAMES_IMAGE", image + "-games")
# nodejs26-debian13:nonroot, by digest.
games_base := "gcr.io/distroless/nodejs26-debian13@sha256:98f3e55809fbef854a14bbcfc7a83e70906ff818643b60ff1c997a1c9ff49ac9"
games_oci_dir := justfile_directory() / "target/oci-games"

# Writes the example games' amd64 and arm64 images as one OCI image index to
# target/oci-games; CI pushes it beside Innby's, for the chart's `games`.
[doc("Build the example games' image into target/oci-games")]
[group("release")]
games-image tag="dev": games
    @bash scripts/games-image.sh "{{ tag }}" "{{ games_image }}" "{{ revision }}" "{{ games_oci_dir }}" "{{ games_base }}"

# Push the image index from `just image` under each tag given (`skopeo login ghcr.io` first); CI does this
[private]
push tag="dev" *also:
    #!/usr/bin/env bash
    set -euo pipefail
    for tag in {{ tag }} {{ also }}; do
      skopeo copy --all --preserve-digests "oci:{{ oci_dir }}:{{ tag }}" "docker://{{ image }}:$tag"
    done

# Push the image index from `just games-image` under each tag given; CI does this
[private]
push-games tag="dev" *also:
    #!/usr/bin/env bash
    set -euo pipefail
    for tag in {{ tag }} {{ also }}; do
      skopeo copy --all --preserve-digests "oci:{{ games_oci_dir }}:{{ tag }}" "docker://{{ games_image }}:$tag"
    done
