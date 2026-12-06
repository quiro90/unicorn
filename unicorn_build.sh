#!/usr/bin/env bash
# Compila unicorn y Unicorn Manager. Todo lo que genera queda en out/ (no se versiona).
# Ayuda: ./unicorn_build.sh --help. Su par para Windows es unicorn_build.ps1.
set -euo pipefail

usage() {
  cat <<'EOF'
Uso: ./unicorn_build.sh [opciones]

Sin opciones compila unicorn (núcleo, release) y Unicorn Manager, que lo
embebe. Todo queda en out/ (ignorado por git):
  out/unicorn                 el núcleo (CLI)
  out/unicorn-manager         el instalador y administrador gráfico

Opciones (se pueden combinar):
  --core            Solo el núcleo: sin frontend ni Unicorn Manager.
  --test            Antes de compilar corre las verificaciones; si alguna
                    falla, no compila nada. Con --core, solo las de Rust
                    (fmt, clippy, test); sin --core, también las del
                    frontend (svelte-check) y las de Go (gofmt, vet, test).
  --clean           Compilación limpia: borra out/, target/release y lo
                    intermedio del instalador (payload y frontend/dist)
                    antes de empezar, y lo intermedio otra vez al terminar.
                    No toca target/debug ni node_modules.
  --bench           Al terminar mide la recuperación con el binario nuevo
                    (unicorn admin eval sobre tests/fixtures, sin índice y
                    con UNICORN_STATS=0). Tarda segundos.
  --package         Crea además el paquete de distribución
                    unicorn-<versión>-<os>-<arch>.tar.gz y su .sha256.
                    No se combina con --core.
  --version vX.Y.Z  Versión que se graba en Unicorn Manager (por defecto
                    "dev"). Tiene que coincidir con la de Cargo.toml.
  --help            Esta ayuda.

En Linux, Unicorn Manager necesita libgtk-4-dev y libwebkitgtk-6.0-dev.

Ejemplos:
  ./unicorn_build.sh                     núcleo + manager, sin tests
  ./unicorn_build.sh --test              tests; si pasan, núcleo + manager
  ./unicorn_build.sh --core --test       tests de Rust y solo el núcleo
  ./unicorn_build.sh --clean             todo desde cero
  ./unicorn_build.sh --core --bench      núcleo y medición rápida
  ./unicorn_build.sh --version v0.5.2 --package   paquete de release
EOF
}

repo="$(cd "$(dirname "$0")" && pwd)"
installer="$repo/installer"
frontend="$installer/frontend"
payload="$installer/payload"
out="$repo/out"
target="${CARGO_TARGET_DIR:-$repo/target}"
# Git Bash y MSYS en Windows también sirven: el binario lleva .exe.
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*) os=windows; exe=.exe ;;
  Darwin) os=darwin; exe= ;;
  *) os=linux; exe= ;;
esac

core=false test=false clean=false bench=false package=false version=dev

main() {
  read_options "$@"
  local started=$SECONDS

  check_version
  if $clean; then remove_previous; fi
  mkdir -p "$out"

  if $test; then test_rust; fi
  build_core
  if ! $core; then
    build_frontend
    if $test; then test_go; fi
    build_manager
    if $package; then make_package; fi
  fi
  if $bench; then measure_core; fi
  if $clean; then remove_intermediate; fi
  summary $((SECONDS - started))
}

# --- detalles ---

stop() {
  printf '\033[31mERROR: %s\033[0m\n' "$1" >&2
  exit 1
}

step() {
  printf '\n\033[36m==> %s\033[0m\n' "$1"
}

# Flags al estilo GNU (--test) y también con un guion (-test), igual que el script de Windows.
read_options() {
  while [ $# -gt 0 ]; do
    case "$1" in
      -h | --help | -help) usage; exit 0 ;;
      --core | -core) core=true ;;
      --test | -test) test=true ;;
      --clean | -clean) clean=true ;;
      --bench | -bench) bench=true ;;
      --package | -package) package=true ;;
      --version | -version)
        [ $# -ge 2 ] || stop "--version necesita un valor (dev o vX.Y.Z)."
        version="$2"
        shift
        ;;
      *) stop "Opción desconocida: $1 (ver --help)." ;;
    esac
    shift
  done
  if $core && $package; then stop "--package necesita Unicorn Manager: no se combina con --core."; fi
}

# El tag vX.Y.Z tiene que coincidir con la versión del workspace de Cargo.
check_version() {
  [[ $version =~ ^(dev|v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?)$ ]] || stop "Versión inválida: $version (dev o vX.Y.Z)."
  [ "$version" = dev ] && return
  local cargo
  cargo="$(sed -n 's/^version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' "$repo/Cargo.toml" | head -n 1)"
  case "$version" in
    "v$cargo" | "v$cargo"-*) ;;
    *) stop "La versión $version no coincide con la de Cargo.toml ($cargo)." ;;
  esac
}

remove_previous() {
  step "limpieza previa"
  cargo clean --release --manifest-path "$repo/Cargo.toml" --target-dir "$target"
  rm -rf "$out"
  remove_intermediate
}

# Lo que el instalador necesita solo mientras compila. payload/README.md sí se versiona.
remove_intermediate() {
  find "$payload" -type f ! -name README.md -exec rm -f {} +
  rm -rf "$frontend/dist"
}

test_rust() {
  step "verificaciones de Rust (fmt, clippy, test)"
  (
    cd "$repo"
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
  )
}

build_core() {
  step "unicorn (release)"
  cargo build --release --locked -p unicorn-cli --manifest-path "$repo/Cargo.toml" --target-dir "$target"
  cp "$target/release/unicorn$exe" "$out/"
}

build_frontend() {
  step "payload y frontend"
  cp "$out/unicorn$exe" "$payload/"
  cp "$repo/skills/unicorn/SKILL.md" "$payload/"
  (
    cd "$frontend"
    # npm ci solo si faltan las dependencias o cambió el lock: tarda y casi nunca hace falta.
    if [ ! -f node_modules/.package-lock.json ] || [ package-lock.json -nt node_modules/.package-lock.json ]; then
      npm ci --no-audit --no-fund
    fi
    if $test; then npm run check; fi
    npm run build
  )
}

# Después del frontend: el manager embebe frontend/dist y sin él no compila.
test_go() {
  step "verificaciones de Go (gofmt, vet, test)"
  (
    cd "$installer"
    local unformatted
    unformatted="$(gofmt -l .)"
    [ -z "$unformatted" ] || stop "gofmt: sin formato:"$'\n'"$unformatted"
    go vet ./...
    go test ./...
  )
}

build_manager() {
  step "unicorn-manager $version"
  local ldflags="-s -w -X main.version=$version"
  if [ "$os" = windows ]; then ldflags="$ldflags -H windowsgui"; fi
  (
    cd "$installer"
    go build -trimpath -buildvcs=false -ldflags "$ldflags" -o "$out/unicorn-manager$exe" .
  )
}

make_package() {
  step "paquete"
  local arch archive
  case "$(uname -m)" in
    x86_64 | amd64) arch=amd64 ;;
    arm64 | aarch64) arch=arm64 ;;
    *) stop "Arquitectura no soportada: $(uname -m)" ;;
  esac
  archive="unicorn-$version-$os-$arch.tar.gz"
  tar -czf "$out/$archive" -C "$out" "unicorn-manager$exe" -C "$repo" LICENSE README.md README.ES.md
  # sha256sum en Linux, shasum en macOS: la misma línea "<hash>  <archivo>".
  (
    cd "$out"
    if command -v sha256sum >/dev/null; then sha256sum "$archive"; else shasum -a 256 "$archive"; fi
  ) >"$out/$archive.sha256"
}

# Medición barata con el binario recién compilado: no usa índice ni registra estadísticas.
measure_core() {
  step "medición (admin eval, tests/fixtures/basic-queries.json)"
  UNICORN_STATS=0 "$out/unicorn$exe" admin eval "$repo/tests/fixtures/basic-queries.json" --no-index
}

summary() {
  step "listo en $(($1 / 60))m$(($1 % 60))s -> $out"
  local f
  for f in "$out"/*; do
    [ -f "$f" ] || continue
    printf '  %-44s %8s KB\n' "$(basename "$f")" "$(($(wc -c <"$f") / 1024))"
  done
}

main "$@"
