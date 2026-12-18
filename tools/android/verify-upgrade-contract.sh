#!/usr/bin/env bash
# WP6.7 Android upgrade contract check (`docs/FLUTTER_MIGRATION_PLAN.md` §10.2/§10.3, V-13).
#
# Asserts the invariants an in-place 1.0.1 (Compose) -> 2.0.0 (Flutter) upgrade depends on:
#   - the same applicationId (`dev.okarin.azurose`), minSdk 28 and targetSdk 35 in the
#     Flutter app and the frozen legacy build, plus the debug `.dev` side-by-side suffix;
#   - the split-per-ABI versionCode formula `base * 10 + offset` (universal 0, x86_64 1,
#     arm64-v8a 2), including the 2.0.0 base `2000000` -> 20000000 / 20000001 / 20000002,
#     strictly above the legacy maximum versionCode 22;
#   - V-13: the app's `androidComponents { onVariants { ... } }` block sets every split
#     output's versionCode itself (Flutter's own per-ABI `* 1000` callback is registered
#     earlier, and an onVariants callback registered later wins);
#   - the same app-private data dir (`Context.filesDir`) wiring in the Flutter plugin and
#     media service as in legacy `AzuroseApp`, plus the on-disk store names in azurose-core;
#   - release signing only from AZUROSE_KEYSTORE_* / AZUROSE_KEY_* environment variables
#     (never hardcoded), and CI signing only on `workflow_dispatch`, in a separate
#     `apksigner` step that is never given the release build's environment.
#
# Usage:
#   tools/android/verify-upgrade-contract.sh [--root DIR]
#   tools/android/verify-upgrade-contract.sh --self-test
#
# Exit 0 clean, 1 violations, 2 bad usage.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

ROOT="$REPO_ROOT"
SELF_TEST=0
SELF_TEST_TMP=""

# Paths relative to a repository root.
APP_BUILD="app/android/app/build.gradle.kts"
APP_PUBSPEC="app/pubspec.yaml"
LEGACY_BUILD="legacy/android/android/app/build.gradle.kts"
WORKFLOW=".github/workflows/android.yml"
LEGACY_WORKFLOW=".github/workflows/legacy-android-release.yml"
PLUGIN="packages/azurose_platform/android/src/main/kotlin/dev/okarin/azurose/platform/AzurosePlatformPlugin.kt"
SERVICE="packages/azurose_platform/android/src/main/kotlin/dev/okarin/azurose/playback/AzuroseMediaService.kt"
CURRENT_COVER="packages/azurose_platform/android/src/main/kotlin/dev/okarin/azurose/playback/CoverProvider.kt"
LEGACY_APP="legacy/android/android/app/src/main/kotlin/dev/okarin/azurose/app/AzuroseApp.kt"
LEGACY_COVER="legacy/android/android/app/src/main/kotlin/dev/okarin/azurose/playback/CoverProvider.kt"
CORE_LIBRARY="crates/azurose-core/src/library.rs"
CORE_COLLECTIONS="crates/azurose-core/src/collections.rs"
CORE_STATS="crates/azurose-core/src/stats.rs"
CORE_SETTINGS="crates/azurose-core/src/settings.rs"
CORE_SESSION="crates/azurose-core/src/session.rs"
CORE_LISTENS="crates/azurose-core/src/listens/store.rs"
CORE_PATHS="crates/azurose-core/src/paths.rs"

EXPECTED_APPLICATION_ID="dev.okarin.azurose"
EXPECTED_MIN_SDK=28
EXPECTED_TARGET_SDK=35
LEGACY_MAX_VERSION_CODE=22

usage() {
  cat <<'EOF'
Usage: tools/android/verify-upgrade-contract.sh [--root DIR]
       tools/android/verify-upgrade-contract.sh --self-test

Checks the Android in-place upgrade contract (applicationId, SDK levels, debug suffix,
split-per-ABI versionCode formula, versionCode override, filesDir data wiring, on-disk
store names, signing-secret hygiene and CI dispatch-only signing).

  --root DIR    check a different repository root (default: this checkout)
  --self-test   run the fixture mutations against a temporary copy of the tree
  --help        show this help

Every finding is printed as `path:line: rule: message` and makes the command exit 1.
EOF
}

die_usage() {
  printf 'verify-upgrade-contract: %s\n' "$*" >&2
  exit 2
}

CURRENT_ROOT=""

emit() {
  local path=$1
  if [[ -n $CURRENT_ROOT && $path == "$CURRENT_ROOT"/* ]]; then
    path=${path#"$CURRENT_ROOT"/}
  fi
  printf '%s:%s: %s: %s\n' "$path" "$2" "$3" "$4"
}

line_for_key() {
  local file=$1 pattern=$2 line=""
  line=$(grep -nE -- "$pattern" "$file" 2>/dev/null | head -n1 | cut -d: -f1 || true)
  printf '%s\n' "${line:-1}"
}

flat_file() {
  tr '\n' ' ' <"$1" | tr -s '[:space:]' ' '
}

extract_quoted_assignment() {
  local file=$1 key=$2
  sed -nE "s/^[[:space:]]*${key}[[:space:]]*=[[:space:]]*\"([^\"]+)\".*/\\1/p" "$file" | head -n1
}

extract_int_assignment() {
  local file=$1 key=$2
  sed -nE "s/^[[:space:]]*${key}[[:space:]]*=[[:space:]]*([0-9]+).*/\\1/p" "$file" | head -n1
}

# Print the YAML step block starting at `      - name: <name-substring>` up to the next
# step list item. Enough for the fixed step layout of `.github/workflows/android.yml`.
step_block() {
  local file=$1 needle=$2
  awk -v needle="name: $needle" '
    /^      - / {
      inblock = (index($0, needle) > 0)
    }
    inblock { print }
  ' "$file"
}

# require_re FILE RULE HINT_REGEX ERE MESSAGE FLAT_TEXT
require_re() {
  local file=$1 rule=$2 hint=$3 re=$4 message=$5 flat=${6:-}
  if ! grep -Eq -- "$re" <<<"$flat"; then
    emit "$file" "$(line_for_key "$file" "$hint")" "$rule" "$message"
  fi
}

check_build_file() {
  local file=$1 label=$2
  local app_id min_sdk target_sdk debug_suffix version_suffix flat

  app_id=$(extract_quoted_assignment "$file" applicationId)
  if [[ $app_id != "$EXPECTED_APPLICATION_ID" ]]; then
    emit "$file" "$(line_for_key "$file" '^[[:space:]]*applicationId[[:space:]]*=')" \
      "application-id" \
      "$label applicationId is '${app_id:-<missing>}', expected $EXPECTED_APPLICATION_ID (same app id is required for an in-place upgrade)"
  fi

  min_sdk=$(extract_int_assignment "$file" minSdk)
  if [[ $min_sdk != "$EXPECTED_MIN_SDK" ]]; then
    emit "$file" "$(line_for_key "$file" '^[[:space:]]*minSdk[[:space:]]*=')" \
      "sdk" "$label minSdk is '${min_sdk:-<missing>}', expected $EXPECTED_MIN_SDK (matches legacy)"
  fi

  target_sdk=$(extract_int_assignment "$file" targetSdk)
  if [[ $target_sdk != "$EXPECTED_TARGET_SDK" ]]; then
    emit "$file" "$(line_for_key "$file" '^[[:space:]]*targetSdk[[:space:]]*=')" \
      "sdk" "$label targetSdk is '${target_sdk:-<missing>}', expected $EXPECTED_TARGET_SDK (matches legacy)"
  fi

  debug_suffix=$(extract_quoted_assignment "$file" applicationIdSuffix)
  if [[ $debug_suffix != ".dev" ]]; then
    emit "$file" "$(line_for_key "$file" 'applicationIdSuffix')" \
      "debug-suffix" "$label debug applicationIdSuffix is '${debug_suffix:-<missing>}', expected \".dev\" (side-by-side debug build)"
  fi
  local release_suffix
  release_suffix=$(awk '
    /^[[:space:]]*release[[:space:]]*\{/ { in_rel = 1; depth = 0 }
    in_rel {
      for (i = 1; i <= length($0); i++) {
        c = substr($0, i, 1)
        if (c == "{") depth++
        else if (c == "}") depth--
      }
      if ($0 ~ /applicationIdSuffix[[:space:]]*=/) print NR
      if (depth <= 0) in_rel = 0
    }
  ' "$file" | head -n1 || true)
  if [[ -n $release_suffix ]]; then
    emit "$file" "$release_suffix" \
      "application-id" "$label release buildType must not set applicationIdSuffix (release must keep $EXPECTED_APPLICATION_ID)"
  fi

  version_suffix=$(extract_quoted_assignment "$file" versionNameSuffix)
  if [[ $version_suffix != "-dev" ]]; then
    emit "$file" "$(line_for_key "$file" 'versionNameSuffix')" \
      "debug-suffix" "$label debug versionNameSuffix is '${version_suffix:-<missing>}', expected \"-dev\""
  fi

  # Release signing comes only from the four environment variables (none are literals).
  local var
  for var in AZUROSE_KEYSTORE_PATH AZUROSE_KEYSTORE_PASSWORD AZUROSE_KEY_ALIAS AZUROSE_KEY_PASSWORD; do
    if ! grep -Fq "envOrNull(\"$var\")" "$file"; then
      emit "$file" "$(line_for_key "$file" 'AZUROSE_KEYSTORE_PATH')" \
        "signing-secret" "$label must read $var through envOrNull (never hardcode keystore data)"
    fi
  done
  if ! grep -Fq 'providers.environmentVariable(name)' "$file"; then
    emit "$file" "$(line_for_key "$file" 'fun envOrNull')" \
      "signing-secret" "$label envOrNull must use providers.environmentVariable so Gradle tracks secrets as inputs"
  fi

  # Literal passwords / aliases / keystore paths in signingConfigs would be committed secrets.
  local literal
  literal=$(grep -nE -- '^[[:space:]]*(storePassword|keyPassword|keyAlias)[[:space:]]*=[[:space:]]*"|^[[:space:]]*storeFile[[:space:]]*=[[:space:]]*file\([[:space:]]*"' "$file" || true)
  if [[ -n $literal ]]; then
    local line
    line=$(printf '%s\n' "$literal" | head -n1 | cut -d: -f1)
    emit "$file" "$line" "signing-secret" \
      "$label contains a literal signing credential or keystore path; signing inputs must come from AZUROSE_KEY* environment variables"
  fi

  flat=$(flat_file "$file")
  require_re "$file" "signing-secret" 'hasReleaseSigning' \
    'hasReleaseSigning = ksPath != null && ksPass != null && ksAlias != null && ksKeyPass != null' \
    "$label must require all four AZUROSE_KEY* values before release signing (all-or-nothing)" "$flat"
  if grep -Eq -- '-----BEGIN [A-Z ]*PRIVATE KEY-----' "$file"; then
    emit "$file" 1 "signing-secret" "$label embeds a private key"
  fi
}

check_core_store() {
  local root=$1 rel=$2 rule_re=$3 message=$4
  local file="$root/$rel" flat
  flat=$(flat_file "$file")
  require_re "$file" "data-store" "$(basename "$rel")" "$rule_re" "$message" "$flat"
}

scan_contract() {
  local root=$1
  CURRENT_ROOT="$root"
  local required_files=(
    "$APP_BUILD" "$APP_PUBSPEC" "$LEGACY_BUILD" "$WORKFLOW" "$LEGACY_WORKFLOW"
    "$PLUGIN" "$SERVICE" "$CURRENT_COVER" "$LEGACY_APP" "$LEGACY_COVER"
    "$CORE_LIBRARY" "$CORE_COLLECTIONS" "$CORE_STATS" "$CORE_SETTINGS"
    "$CORE_SESSION" "$CORE_LISTENS" "$CORE_PATHS"
  )
  local rel missing=0
  for rel in "${required_files[@]}"; do
    if [[ ! -f "$root/$rel" ]]; then
      emit "$rel" 1 "missing-file" "required file not found"
      missing=1
    fi
  done
  (( missing == 0 )) || return 0

  local cur_build="$root/$APP_BUILD"
  local legacy_build="$root/$LEGACY_BUILD"
  local workflow="$root/$WORKFLOW"
  local legacy_workflow="$root/$LEGACY_WORKFLOW"
  local plugin="$root/$PLUGIN"
  local service="$root/$SERVICE"
  local cur_cover="$root/$CURRENT_COVER"
  local legacy_app="$root/$LEGACY_APP"
  local legacy_cover="$root/$LEGACY_COVER"

  check_build_file "$cur_build" "Flutter app build"
  check_build_file "$legacy_build" "legacy app build"

  # --- versionCode scheme (§10.2) and V-13 override --------------------------------
  local cur_flat
  cur_flat=$(flat_file "$cur_build")

  require_re "$cur_build" "version-code" 'releaseVersionCode' \
    'providers\.gradleProperty\("versionCode"\).*toInt\(\).*getOrElse\(flutter\.versionCode\)' \
    "base versionCode must come from -PversionCode or flutter.versionCode (pubspec build number)" "$cur_flat"
  require_re "$cur_build" "version-code" 'splitPerAbi' \
    'providers\.gradleProperty\("split-per-abi"\)' \
    "split-per-ABI mode must read the split-per-abi Gradle property Flutter sets" "$cur_flat"
  require_re "$cur_build" "version-code" 'splits' \
    'isEnable = splitPerAbi' \
    "splits.abi must be enabled from splitPerAbi" "$cur_flat"
  require_re "$cur_build" "version-code" 'include\(' \
    'include\("arm64-v8a", "x86_64"\)' \
    "split ABIs must remain arm64-v8a and x86_64" "$cur_flat"
  require_re "$cur_build" "version-code" 'isUniversalApk' \
    'isUniversalApk = true' \
    "the universal split APK must stay enabled" "$cur_flat"
  require_re "$cur_build" "version-code" 'versionCode = releaseVersionCode' \
    'versionCode = releaseVersionCode' \
    "defaultConfig.versionCode must be releaseVersionCode" "$cur_flat"
  require_re "$cur_build" "version-code" 'versionName = flutter.versionName' \
    'versionName = flutter\.versionName' \
    "defaultConfig.versionName must be flutter.versionName" "$cur_flat"

  # V-13: Flutter registers its own onVariants callback when the plugin is applied in the
  # plugins block. The app's androidComponents callback at the end of the build script is
  # registered after it, so its output.versionCode.set(...) wins for every split output.
  require_re "$cur_build" "v13-override" 'androidComponents' \
    'androidComponents \{ onVariants \{' \
    "app build script must register an androidComponents onVariants override after the Flutter plugin" "$cur_flat"
  require_re "$cur_build" "v13-override" 'splitPerAbi\) return@onVariants' \
    'if \(!splitPerAbi\) return@onVariants' \
    "the versionCode override must only run for split-per-ABI builds" "$cur_flat"
  require_re "$cur_build" "v13-override" 'abiVersionOffsets' \
    'val abiVersionOffsets = mapOf\("x86_64" to 1, "arm64-v8a" to 2\)' \
    "ABI offsets must be universal=0 (no filter), x86_64=1, arm64-v8a=2" "$cur_flat"
  require_re "$cur_build" "v13-override" 'FilterType\.ABI' \
    'firstOrNull \{ it\.filterType == FilterConfiguration\.FilterType\.ABI \} \?\.identifier' \
    "the override must read each output's ABI filter identifier" "$cur_flat"
  require_re "$cur_build" "v13-override" 'output\.versionCode\.set' \
    'output\.versionCode\.set\(releaseVersionCode \* 10 \+ \(abiVersionOffsets\[abi\] \?: 0\)\)' \
    "every split output versionCode must be releaseVersionCode * 10 + offset (universal 0)" "$cur_flat"

  # Real repo versionCode inputs:
  # 1) When app/pubspec.yaml is bumped to >= 2.0.0, its +<code> must match
  #    MAJOR*1_000_000 + MINOR*1_000 + PATCH and its split codes must exceed legacy floor 22.
  local pubspec="$root/$APP_PUBSPEC"
  local pub_ver
  pub_ver=$(sed -nE 's/^[[:space:]]*version:[[:space:]]*([0-9]+\.[0-9]+\.[0-9]+\+[0-9]+).*/\1/p' "$pubspec" | head -n1)
  if [[ -z $pub_ver ]]; then
    emit "$APP_PUBSPEC" "$(line_for_key "$pubspec" '^version:')" "version-code" \
      "app/pubspec.yaml must declare version: MAJOR.MINOR.PATCH+CODE"
  else
    local semver="${pub_ver%+*}"
    local build_num="${pub_ver#*+}"
    local major minor patch
    IFS=. read -r major minor patch <<<"$semver"
    if (( major >= 2 )); then
      local expected_base=$((major * 1000000 + minor * 1000 + patch))
      if (( build_num != expected_base )); then
        emit "$APP_PUBSPEC" "$(line_for_key "$pubspec" '^version:')" "version-code" \
          "pubspec build number +$build_num for $semver must equal $expected_base (plan §10.2)"
      fi
      if (( build_num * 10 <= LEGACY_MAX_VERSION_CODE )); then
        emit "$APP_PUBSPEC" "$(line_for_key "$pubspec" '^version:')" "version-code" \
          "pubspec split base $((build_num * 10)) must exceed legacy floor $LEGACY_MAX_VERSION_CODE"
      fi
    fi
  fi

  # 2) CI 'Verify the split APKs' step must keep the legacy-floor (> 22) and signer-cert checks.
  local verify_block
  verify_block=$(step_block "$workflow" "Verify the split APKs")
  if [[ -z $verify_block ]]; then
    emit "$WORKFLOW" 1 "version-code" "missing 'Verify the split APKs' step in android.yml"
  else
    if ! grep -Eq 'UNI_CODE.*<=.*22|UNI_CODE.*-le.*22' <<<"$verify_block"; then
      emit "$WORKFLOW" "$(line_for_key "$workflow" 'Verify the split APKs')" "version-code" \
        "CI split-APK verification must guard UNI_CODE > $LEGACY_MAX_VERSION_CODE"
    fi
    if ! grep -Fq 'EXPECTED_CERT_SHA256' <<<"$verify_block"; then
      emit "$WORKFLOW" "$(line_for_key "$workflow" 'Verify the split APKs')" "ci-signing" \
        "CI split-APK verification must check signer certificate SHA-256 against EXPECTED_CERT_SHA256"
    fi
  fi

  # --- Data dir wiring (§10.3) -----------------------------------------------------
  local legacy_app_flat plugin_flat service_flat
  legacy_app_flat=$(flat_file "$legacy_app")
  require_re "$legacy_app" "app-dir" 'AzuroseEngine' \
    'AzuroseEngine\(filesDir\.absolutePath\)' \
    "legacy Application must construct the engine with filesDir.absolutePath" "$legacy_app_flat"

  plugin_flat=$(flat_file "$plugin")
  require_re "$plugin" "app-dir" 'engineInit' \
    'engineInit\((appContext|context)\.filesDir\.absolutePath, backend\)' \
    "AzurosePlatformPlugin.ensureEngine must call engineInit(appContext.filesDir.absolutePath, backend)" "$plugin_flat"
  local plugin_inits
  plugin_inits=$( (grep -o 'engineInit(' <<<"$plugin_flat" || true) | wc -l | tr -d '[:space:] ')
  if [[ $plugin_inits != "1" ]]; then
    emit "$plugin" "$(line_for_key "$plugin" 'engineInit')" "app-dir" \
      "expected exactly one engineInit call in AzurosePlatformPlugin (found $plugin_inits)"
  fi

  service_flat=$(flat_file "$service")
  require_re "$service" "app-dir" 'engineInit' \
    'engineInit\(filesDir\.absolutePath, backend\)' \
    "AzuroseMediaService must call engineInit(filesDir.absolutePath, backend)" "$service_flat"
  local service_inits
  service_inits=$( (grep -o 'engineInit(' <<<"$service_flat" || true) | wc -l | tr -d '[:space:] ')
  if [[ $service_inits != "1" ]]; then
    emit "$service" "$(line_for_key "$service" 'engineInit')" "app-dir" \
      "expected exactly one engineInit call in AzuroseMediaService (found $service_inits)"
  fi

  local cover_flat
  cover_flat=$(flat_file "$legacy_cover")
  require_re "$legacy_cover" "app-dir" 'COVERS_DIR' \
    'File\(ctx\.filesDir, COVERS_DIR\)' \
    "legacy CoverProvider must serve covers from ctx.filesDir/covers" "$cover_flat"
  require_re "$legacy_cover" "app-dir" 'COVERS_DIR =' \
    'const val COVERS_DIR = "covers"' \
    "legacy COVERS_DIR must be \"covers\"" "$cover_flat"

  cover_flat=$(flat_file "$cur_cover")
  require_re "$cur_cover" "app-dir" 'COVERS_DIR' \
    'File\(ctx\.filesDir, COVERS_DIR\)' \
    "Flutter CoverProvider must serve covers from ctx.filesDir/covers" "$cover_flat"
  require_re "$cur_cover" "app-dir" 'COVERS_DIR =' \
    'const val COVERS_DIR = "covers"' \
    "Flutter COVERS_DIR must be \"covers\"" "$cover_flat"

  # On-disk stores must stay anchored at CoverPaths::app_dir(), which is filesDir on Android.
  check_core_store "$root" "$CORE_LIBRARY" \
    'CoverPaths::app_dir\(\)\.join\("library\.json"\)' \
    "library.json must stay at <app_dir>/library.json"
  check_core_store "$root" "$CORE_COLLECTIONS" \
    'CoverPaths::app_dir\(\)\.join\("native-collections\.json"\)' \
    "native-collections.json must stay at <app_dir>/native-collections.json"
  check_core_store "$root" "$CORE_STATS" \
    'CoverPaths::app_dir\(\)\.join\("native-stats\.json"\)' \
    "native-stats.json must stay at <app_dir>/native-stats.json"
  check_core_store "$root" "$CORE_SETTINGS" \
    'CoverPaths::app_dir\(\)\.join\("native-settings\.json"\)' \
    "native-settings.json must stay at <app_dir>/native-settings.json"
  check_core_store "$root" "$CORE_SESSION" \
    'CoverPaths::app_dir\(\)\.join\("native-session\.json"\)' \
    "native-session.json must stay at <app_dir>/native-session.json"
  check_core_store "$root" "$CORE_LISTENS" \
    'CoverPaths::app_dir\(\)\.join\("listens"\)' \
    "listening history must stay at <app_dir>/listens/"
  check_core_store "$root" "$CORE_LISTENS" \
    'format!\("\{year\}\.jsonl"\)' \
    "listening history files must stay <app_dir>/listens/<year>.jsonl"
  check_core_store "$root" "$CORE_PATHS" \
    'Self::app_dir\(\)\.join\("covers"\)' \
    "cover cache must stay at <app_dir>/covers"

  # --- Signing secrets are never hardcoded -----------------------------------------
  local secret_artifact
  while IFS= read -r -d '' secret_artifact; do
    local relpath=${secret_artifact#"$root"/}
    emit "$relpath" 1 "signing-secret" \
      "keystore / key.properties files must never be committed to the repository"
  done < <(find "$root/app/android" "$root/legacy/android/android" "$root/tools/android" \
    -type f \( -name '*.p12' -o -name '*.jks' -o -name '*.keystore' -o -name 'key.properties' \) \
    -print0 2>/dev/null)

  # --- CI: signing only on workflow_dispatch, in a separate apksigner step ---------
  if ! grep -Eq '^[[:space:]]*workflow_dispatch:[[:space:]]*$' "$workflow"; then
    emit "$WORKFLOW" "$(line_for_key "$workflow" '^on:')" "ci-signing" \
      "android.yml must keep workflow_dispatch as the trusted signing trigger"
  fi

  local meta_block unsigned_block debug_block sign_block
  meta_block=$(step_block "$workflow" "Resolve signing")
  unsigned_block=$(step_block "$workflow" "Build unsigned release APKs")
  debug_block=$(step_block "$workflow" "Build debug APKs")
  sign_block=$(step_block "$workflow" "Sign release APKs")

  if [[ -z $meta_block ]]; then
    emit "$WORKFLOW" 1 "ci-signing" "missing 'Resolve signing (workflow_dispatch only)' step"
  fi
  if ! grep -Fq "IS_DISPATCH: \${{ github.event_name == 'workflow_dispatch' }}" <<<"$meta_block"; then
    emit "$WORKFLOW" "$(line_for_key "$workflow" 'Resolve signing')" "ci-signing" \
      "signing resolution must gate on github.event_name == 'workflow_dispatch'"
  fi
  if ! grep -Fq 'if [[ "${IS_DISPATCH}" != "true" ]]; then' <<<"$meta_block"; then
    emit "$WORKFLOW" "$(line_for_key "$workflow" 'Resolve signing')" "ci-signing" \
      "signing resolution must take the unsigned/debug path when not workflow_dispatch"
  fi
  local gate_line sign_true_line sign_true_count
  gate_line=$(line_for_key "$workflow" 'if \[\[ "\$\{IS_DISPATCH\}" != "true" \]\]')
  sign_true_line=$(line_for_key "$workflow" 'echo "sign=true"')
  sign_true_count=$(grep -cF 'echo "sign=true"' <<<"$meta_block" || true)
  if [[ $sign_true_count -ne 1 ]]; then
    emit "$WORKFLOW" "$sign_true_line" "ci-signing" \
      "expected exactly one sign=true branch, inside the dispatch-gated signing resolution"
  elif (( gate_line >= sign_true_line )); then
    emit "$WORKFLOW" "$sign_true_line" "ci-signing" \
      "sign=true must only be reachable after the workflow_dispatch gate"
  fi

  local secret_var
  for secret_var in ANDROID_KEYSTORE_BASE64 ANDROID_KEYSTORE_PASSWORD ANDROID_KEY_ALIAS ANDROID_KEY_PASSWORD; do
    if ! grep -Fq "secrets.$secret_var" <<<"$meta_block"; then
      emit "$WORKFLOW" "$(line_for_key "$workflow" 'Resolve signing')" "ci-signing" \
        "signing resolution must read $secret_var from repository secrets"
    fi
  done

  if [[ -z $unsigned_block ]]; then
    emit "$WORKFLOW" 1 "ci-signing" "missing 'Build unsigned release APKs (split per ABI)' step"
  else
    if ! grep -Fq 'flutter build apk --release --split-per-abi' <<<"$unsigned_block"; then
      emit "$WORKFLOW" "$(line_for_key "$workflow" 'Build unsigned release APKs')" "ci-signing" \
        "release build step must run flutter build apk --release --split-per-abi"
    fi
    if grep -Eq 'AZUROSE_KEYSTORE_|AZUROSE_KEY_' <<<"$unsigned_block"; then
      emit "$WORKFLOW" "$(line_for_key "$workflow" 'Build unsigned release APKs')" "ci-signing" \
        "release APK build must stay unsigned: no AZUROSE_KEY* signing variables may reach Gradle/Cargokit"
    fi
  fi

  if [[ -z $debug_block ]]; then
    emit "$WORKFLOW" 1 "ci-signing" "missing 'Build debug APKs' step"
  else
    if ! grep -Fq 'flutter build apk --debug' <<<"$debug_block"; then
      emit "$WORKFLOW" "$(line_for_key "$workflow" 'Build debug APKs')" "ci-signing" \
        "push/pull-request path must build the debug APK"
    fi
    if ! grep -Fq "if: steps.meta.outputs.sign != 'true'" <<<"$debug_block"; then
      emit "$WORKFLOW" "$(line_for_key "$workflow" 'Build debug APKs')" "ci-signing" \
        "debug build must be the fallback when signing is not requested"
    fi
  fi

  if [[ -z $sign_block ]]; then
    emit "$WORKFLOW" 1 "ci-signing" "missing 'Sign release APKs (apksigner)' step"
  else
    if ! grep -Fq "if: steps.meta.outputs.sign == 'true'" <<<"$sign_block"; then
      emit "$WORKFLOW" "$(line_for_key "$workflow" 'Sign release APKs')" "ci-signing" \
        "apksigner signing step must only run when the dispatch-gated sign output is true"
    fi
    if ! grep -Fq 'apksigner' <<<"$sign_block"; then
      emit "$WORKFLOW" "$(line_for_key "$workflow" 'Sign release APKs')" "ci-signing" \
        "signing step must sign the built APKs with apksigner"
    fi
    for secret_var in \
      'AZUROSE_KEYSTORE_PATH: ${{ steps.meta.outputs.keystore_path }}' \
      'AZUROSE_KEYSTORE_PASSWORD: ${{ secrets.ANDROID_KEYSTORE_PASSWORD }}' \
      'AZUROSE_KEY_ALIAS: ${{ secrets.ANDROID_KEY_ALIAS }}' \
      'AZUROSE_KEY_PASSWORD: ${{ secrets.ANDROID_KEY_PASSWORD }}'; do
      if ! grep -Fq "$secret_var" <<<"$sign_block"; then
        emit "$WORKFLOW" "$(line_for_key "$workflow" 'Sign release APKs')" "ci-signing" \
          "apksigner step must pass the signing inputs via the dispatch-decoded keystore and repository secrets ($secret_var)"
      fi
    done
  fi

  # No literal values in the signing-secret env slots of either workflow.
  local literal_secret
  literal_secret=$(grep -nE -- \
    '^[[:space:]]*(KEYSTORE_B64|KEYSTORE_PASS|KEYSTORE_ALIAS|KEY_PASS|AZUROSE_KEYSTORE_PASSWORD|AZUROSE_KEY_ALIAS|AZUROSE_KEY_PASSWORD)[[:space:]]*:[[:space:]]*[^$[:space:]]' \
    "$workflow" "$legacy_workflow" || true)
  if [[ -n $literal_secret ]]; then
    while IFS=: read -r file line _rest; do
      [[ -z $file ]] && continue
      emit "${file#"$root"/}" "$line" "signing-secret" \
        "workflow contains a literal signing credential; read it from repository secrets"
    done <<<"$literal_secret"
  fi

  # The frozen legacy release workflow uses the same four secret names (same keystore).
  local legacy_secret_var
  for legacy_secret_var in \
    ANDROID_KEYSTORE_BASE64 ANDROID_KEYSTORE_PASSWORD ANDROID_KEY_ALIAS ANDROID_KEY_PASSWORD; do
    if ! grep -Fq "secrets.$legacy_secret_var" "$legacy_workflow"; then
      emit "$LEGACY_WORKFLOW" "$(line_for_key "$legacy_workflow" 'secrets\.')" "ci-signing" \
        "legacy release workflow must keep the shared secret name $legacy_secret_var"
    fi
  done

  return 0
}

make_fixture() {
  local dest=$1
  local files=(
    "$APP_BUILD" "$APP_PUBSPEC" "$LEGACY_BUILD" "$WORKFLOW" "$LEGACY_WORKFLOW"
    "$PLUGIN" "$SERVICE" "$CURRENT_COVER" "$LEGACY_APP" "$LEGACY_COVER"
    "$CORE_LIBRARY" "$CORE_COLLECTIONS" "$CORE_STATS" "$CORE_SETTINGS"
    "$CORE_SESSION" "$CORE_LISTENS" "$CORE_PATHS"
  )
  local rel
  mkdir -p "$dest"
  for rel in "${files[@]}"; do
    mkdir -p "$dest/$(dirname "$rel")"
    cp "$REPO_ROOT/$rel" "$dest/$rel"
  done
}

self_test() {
  local failures=0
  local base="$REPO_ROOT"

  printf 'verify-upgrade-contract --self-test\n'

  SELF_TEST_TMP=$(mktemp -d "${TMPDIR:-/tmp}/azurose-upgrade-contract.XXXXXX")
  trap 'rm -rf "${SELF_TEST_TMP:-}"' EXIT

  local fixture="$SELF_TEST_TMP/base"
  make_fixture "$fixture"

  local out
  out=$(scan_contract "$fixture")
  if [[ -z $out ]]; then
    printf '  ok   the current tree satisfies the upgrade contract\n'
  else
    failures=$((failures + 1))
    printf '  FAIL the current tree satisfies the upgrade contract (%s)\n' "$out"
  fi

  expect_rule() {
    local name=$1 rule=$2 output=$3
    if [[ -n $output && $output == *": $rule:"* ]]; then
      printf '  ok   %s reports %s\n' "$name" "$rule"
    else
      failures=$((failures + 1))
      printf '  FAIL %s reports %s (got: %s)\n' "$name" "$rule" "${output:-no findings}"
    fi
  }

  new_case() {
    local name=$1 dest="$SELF_TEST_TMP/$1"
    rm -rf "$dest"
    cp -R "$fixture" "$dest"
    printf '%s\n' "$dest"
  }

  local dir
  dir=$(new_case wrong-appid)
  sed -i 's/applicationId = "dev.okarin.azurose"/applicationId = "dev.okarin.other"/' "$dir/$APP_BUILD"
  expect_rule "a changed Flutter applicationId" "application-id" "$(scan_contract "$dir")"

  dir=$(new_case wrong-minsdk)
  sed -i 's/minSdk = 28/minSdk = 29/' "$dir/$APP_BUILD"
  expect_rule "a raised Flutter minSdk" "sdk" "$(scan_contract "$dir")"

  dir=$(new_case wrong-targetsdk)
  sed -i 's/targetSdk = 35/targetSdk = 36/' "$dir/$LEGACY_BUILD"
  expect_rule "a changed legacy targetSdk" "sdk" "$(scan_contract "$dir")"

  dir=$(new_case missing-debug-suffix)
  sed -i '/applicationIdSuffix = "\.dev"/d' "$dir/$APP_BUILD"
  expect_rule "a missing debug .dev suffix" "debug-suffix" "$(scan_contract "$dir")"

  dir=$(new_case wrong-version-formula)
  sed -i 's/releaseVersionCode \* 10/releaseVersionCode * 100/' "$dir/$APP_BUILD"
  expect_rule "a wrong split versionCode multiplier" "v13-override" "$(scan_contract "$dir")"

  dir=$(new_case swapped-abi-offsets)
  sed -i 's/"x86_64" to 1, "arm64-v8a" to 2/"x86_64" to 2, "arm64-v8a" to 1/' "$dir/$APP_BUILD"
  expect_rule "swapped ABI versionCode offsets" "v13-override" "$(scan_contract "$dir")"

  dir=$(new_case plugin-wrong-dir)
  sed -i -E 's/engineInit\((appContext|context)\.filesDir\.absolutePath, backend\)/engineInit(\1.cacheDir.absolutePath, backend)/' "$dir/$PLUGIN"
  expect_rule "plugin engineInit using cacheDir" "app-dir" "$(scan_contract "$dir")"

  dir=$(new_case service-wrong-dir)
  sed -i 's/engineInit(filesDir\.absolutePath, backend)/engineInit(cacheDir.absolutePath, backend)/' "$dir/$SERVICE"
  expect_rule "service engineInit using cacheDir" "app-dir" "$(scan_contract "$dir")"

  dir=$(new_case legacy-wrong-dir)
  sed -i 's/AzuroseEngine(filesDir\.absolutePath)/AzuroseEngine(cacheDir.absolutePath)/' "$dir/$LEGACY_APP"
  expect_rule "legacy engine constructor using cacheDir" "app-dir" "$(scan_contract "$dir")"

  dir=$(new_case renamed-store)
  sed -i 's/join("library\.json")/join("library2.json")/' "$dir/$CORE_LIBRARY"
  expect_rule "a renamed library.json store" "data-store" "$(scan_contract "$dir")"

  dir=$(new_case hardcoded-password)
  sed -i 's/storePassword = ksPass/storePassword = "hunter2"/' "$dir/$APP_BUILD"
  expect_rule "a hardcoded keystore password" "signing-secret" "$(scan_contract "$dir")"

  dir=$(new_case bypassed-dispatch-gate)
  sed -i "s/^\([[:space:]]*\)IS_DISPATCH: .*/\1IS_DISPATCH: 'true'/" "$dir/$WORKFLOW"
  expect_rule "a bypassed workflow_dispatch gate" "ci-signing" "$(scan_contract "$dir")"

  dir=$(new_case signing-secret-in-build)
  sed -i '/AZUROSE_FANART_KEY:/a\          AZUROSE_KEYSTORE_PASSWORD: ${{ secrets.ANDROID_KEYSTORE_PASSWORD }}' "$dir/$WORKFLOW"
  expect_rule "signing secrets exposed to the unsigned release build" "ci-signing" "$(scan_contract "$dir")"

  dir=$(new_case ungated-sign-step)
  sed -i "/- name: Sign release APKs/,/run:/{/if: steps.meta.outputs.sign ==/d;}" "$dir/$WORKFLOW"
  expect_rule "an apksigner step without the sign gate" "ci-signing" "$(scan_contract "$dir")"

  dir=$(new_case bad-200-pubspec)
  sed -i 's/^version: .*/version: 2.0.0+1/' "$dir/$APP_PUBSPEC"
  expect_rule "a 2.0.0 pubspec with stale +1 build number" "version-code" "$(scan_contract "$dir")"

  dir=$(new_case release-appid-suffix)
  sed -i '/release {/a\            applicationIdSuffix = ".free"' "$dir/$APP_BUILD"
  expect_rule "a release applicationIdSuffix breaking upgrade" "application-id" "$(scan_contract "$dir")"

  if (( failures == 0 )); then
    printf 'verify-upgrade-contract: self-test OK\n'
    return 0
  fi
  printf 'verify-upgrade-contract: self-test FAILED\n'
  return 1
}

while (( $# > 0 )); do
  case $1 in
    --root)
      (( $# >= 2 )) || die_usage "--root requires a directory"
      ROOT=$2
      shift 2
      ;;
    --self-test)
      SELF_TEST=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      die_usage "unknown argument: $1 (try --help)"
      ;;
  esac
done

if (( SELF_TEST == 1 )); then
  self_test
  exit $?
fi

if [[ ! -d $ROOT ]]; then
  die_usage "root directory does not exist: $ROOT"
fi
ROOT=$(cd "$ROOT" && pwd)

violations=$(scan_contract "$ROOT")
if [[ -n $violations ]]; then
  printf '%s\n' "$violations"
  count=$(printf '%s\n' "$violations" | awk 'NF { n++ } END { print n + 0 }')
  printf 'verify-upgrade-contract: %s violation(s) - FAILED\n' "$count"
  exit 1
fi
printf 'verify-upgrade-contract: 0 violations - OK\n'
