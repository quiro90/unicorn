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
                    intermedio del backend (payload, dist y .syso)
                    antes de empezar, y lo intermedio otra vez al terminar.
                    No toca target/debug ni node_modules.
  --purge           Al terminar borra target/ entero (cargo clean): quedan
                    solo los binarios de out/. La próxima compilación
                    arranca de cero (~2 min). Sin --purge, el script avisa
                    si target/ pasa de 10 GB.
  --bench           Al terminar mide la recuperación con el binario nuevo
                    (unicorn admin eval sobre tests/fixtures, sin índice y
                    con UNICORN_STATS=0). Tarda segundos.
  --package         Crea además el paquete de distribución
                    unicorn-<versión>-<os>-<arch>.tar.gz y su .sha256.
                    No se combina con --core.
  --version vX.Y.Z  Versión que se graba en Unicorn Manager (por defecto
                    la de Cargo.toml). Tiene que coincidir con ella.
  --help            Esta ayuda.

Diagnóstico (solo para probar; ninguna se combina con --package, y sin
--core Unicorn Manager embebe ese núcleo):
  --debug           Todo el diagnóstico: hoy, lo mismo que --dev-log.
  --dev-log         Registro de eventos en ~/.unicorn/logs/dev.jsonl (rota a
                    los 5 MB y nunca borra). Guarda comandos y entradas
                    completas. unicorn --version termina en +dev-log.
  --dev-pace        Memoria de sesiones a ritmo de prueba: la ausencia cuenta
                    desde 1 min, no 10. Para verla paso a paso, con --dev-log.
  Ver .litespec/docs/benchmarks.md (Features de compilación para medir).

Necesita en el PATH: cargo (Rust, rustup.rs); sin --core, además go (1.26+)
y npm (Node.js 24+). En Linux, Unicorn Manager necesita además
libgtk-4-dev y libwebkitgtk-6.0-dev. Funciona con el bash 3.2 de macOS.

Ejemplos:
  ./unicorn_build.sh                     núcleo + manager, sin tests
  ./unicorn_build.sh --test              tests; si pasan, núcleo + manager
  ./unicorn_build.sh --core --test       tests de Rust y solo el núcleo
  ./unicorn_build.sh --clean             todo desde cero
  ./unicorn_build.sh --purge             compila y deja solo out/
  ./unicorn_build.sh --core --bench      núcleo y medición rápida
  ./unicorn_build.sh --core --debug      núcleo con registro de diagnóstico
  ./unicorn_build.sh --version v0.5.18 --package   paquete de release
EOF
}

repo="$(cd "$(dirname "$0")" && pwd)"
installer="$repo/installer"
frontend="$installer/frontend"
backend="$installer/backend"
payload="$backend/payload"
# Única fuente del logo: ícono del ejecutable, del acceso directo y de la interfaz.
logo="$repo/assets/unicorn.logo.png"
out="$repo/out"
target="${CARGO_TARGET_DIR:-$repo/target}"
# Git Bash y MSYS en Windows también sirven: el binario lleva .exe.
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*) os=windows; exe=.exe ;;
  Darwin) os=darwin; exe= ;;
  *) os=linux; exe= ;;
esac

core=false test=false clean=false purge=false bench=false package=false version=
dev_log=false dev_pace=false
# Las features de diagnóstico de unicorn-cli que pidieron los flags, separadas por comas.
features=

main() {
  read_options "$@"
  local started=$SECONDS

  check_version
  check_tools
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
  if $purge; then remove_target; else check_target_size; fi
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
      --purge | -purge) purge=true ;;
      --bench | -bench) bench=true ;;
      --package | -package) package=true ;;
      --debug | -debug | --dev-log | -dev-log) dev_log=true ;;
      --dev-pace | -dev-pace) dev_pace=true ;;
      --version | -version)
        [ $# -ge 2 ] || stop "--version necesita un valor (vX.Y.Z)."
        version="$2"
        shift
        ;;
      *) stop "Opción desconocida: $1 (ver --help)." ;;
    esac
    shift
  done
  if $core && $package; then stop "--package necesita Unicorn Manager: no se combina con --core."; fi
  if $package && { $dev_log || $dev_pace; }; then
    stop "--package es una release: no se combina con --debug, --dev-log ni --dev-pace."
  fi
  if $dev_log; then features="dev-log"; fi
  if $dev_pace; then features="${features:+$features,}dev-pace"; fi
}

# El tag vX.Y.Z tiene que coincidir con la versión del workspace de Cargo.
check_version() {
  local cargo
  cargo="$(sed -n 's/^version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' "$repo/Cargo.toml" | head -n 1)"
  # Sin --version, el Manager lleva la versión del workspace: así se ve cuál está instalado.
  if [ -z "$version" ]; then version="v$cargo"; return; fi
  [[ $version =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || stop "Versión inválida: $version (vX.Y.Z)."
  case "$version" in
    "v$cargo" | "v$cargo"-*) ;;
    *) stop "La versión $version no coincide con la de Cargo.toml ($cargo)." ;;
  esac
}

# Antes de compilar nada: qué falta y dónde se consigue.
check_tools() {
  local missing=""
  command -v cargo >/dev/null || missing="$missing"$'
'"  cargo -> Rust: https://rustup.rs"
  if ! $core; then
    command -v go >/dev/null || missing="$missing"$'
'"  go -> Go 1.26+: https://go.dev/dl"
    command -v npm >/dev/null || missing="$missing"$'
'"  npm -> Node.js 24+: https://nodejs.org"
  fi
  [ -z "$missing" ] || stop "faltan herramientas en el PATH:$missing"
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
  rm -f "$backend"/rsrc_windows_*.syso
  rm -rf "$backend/dist"
}

# cargo nunca poda target/: cada cambio de código, feature o versión de Rust deja otra copia.
remove_target() {
  step "purga de target/ (cargo clean)"
  cargo clean --manifest-path "$repo/Cargo.toml" --target-dir "$target"
}

# Es solo un aviso, después de una compilación que ya salió bien: si no se puede medir (otro
# cargo borra archivos de target/ mientras `du` lo recorre), no avisa y el script sigue.
check_target_size() {
  local size_kb
  [ -d "$target" ] || return 0
  size_kb="$(du -sk "$target" 2>/dev/null | cut -f1)" || return 0
  case "$size_kb" in '' | *[!0-9]*) return 0 ;; esac
  if [ "$size_kb" -gt $((10 * 1024 * 1024)) ]; then
    printf '\n\033[33mAVISO: target/ ocupa %s GB. Para liberarlo: ./unicorn_build.sh --purge\033[0m\n' \
      "$(awk -v kb="$size_kb" 'BEGIN { printf "%.1f", kb / 1048576 }')"
  fi
}

# Clippy y los tests corren dos veces: sin features y con todas las de diagnóstico, así el código
# que solo existe con ellas no se rompe sin que nadie lo note. No dependen de los flags.
test_rust() {
  step "verificaciones de Rust (fmt, clippy, test; sin y con diagnóstico)"
  local diagnostic=unicorn-cli/dev-log,unicorn-cli/dev-pace
  (
    cd "$repo"
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo clippy --workspace --all-targets --locked --features "$diagnostic" -- -D warnings
    cargo test --workspace --locked
    cargo test --workspace --locked --features "$diagnostic"
  )
}

build_core() {
  step "unicorn (release${features:+ + ${features//,/ + }})"
  # sin comillas afuera: sin features no queda ningún argumento (bash 3.2 y `set -u` no aceptan
  # un arreglo vacío)
  cargo build --release --locked -p unicorn-cli ${features:+--features "$features"} \
    --manifest-path "$repo/Cargo.toml" --target-dir "$target"
  cp "$target/release/unicorn$exe" "$out/"
}

build_frontend() {
  step "payload y frontend"
  cp "$out/unicorn$exe" "$payload/"
  cp "$repo/skills/unicorn/SKILL.md" "$payload/"
  # El logo es el ícono del acceso directo de Linux; la interfaz lo importa de assets/.
  cp "$logo" "$payload/unicorn.png"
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

# Después del frontend: el Manager embebe backend/dist y sin él no compila.
test_go() {
  step "verificaciones de Go (gofmt, vet, test)"
  (
    cd "$backend"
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
    cd "$backend"
    # El ícono del .exe sale del logo en cada compilación: cambiar el PNG alcanza.
    if [ "$os" = windows ]; then go run ./cmd/syso "$logo"; fi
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
  if [ -n "$features" ]; then
    local embedded=" Unicorn Manager lo embebe."
    if $core; then embedded=; fi
    printf '\n\033[33mAVISO: binario de diagnóstico (%s): no distribuir.%s\033[0m\n' "${features//,/, }" "$embedded"
  fi
}

main "$@"
