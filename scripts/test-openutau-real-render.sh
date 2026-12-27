#!/usr/bin/env bash
# Optional local acoustic check. Requires an installed compatible DiffSinger bank
# and vocoder. Uses only synthetic Verse scores and an isolated OpenUtau host.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
: "${VERSE_RENDER_BANK:?Set an absolute DiffSinger singer directory}"
: "${VERSE_RENDER_VOCODER:?Set an absolute vocoder directory}"
: "${VERSE_RENDER_OUTPUT:?Set a new absolute output directory}"
[[ "$VERSE_RENDER_BANK" = /* && "$VERSE_RENDER_VOCODER" = /* && "$VERSE_RENDER_OUTPUT" = /* ]]
test -f "$VERSE_RENDER_BANK/character.txt"
test -f "$VERSE_RENDER_VOCODER/vocoder.yaml"
mkdir "$VERSE_RENDER_OUTPUT"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/verse-real-render.XXXXXX")"
WORK="$(cd "$WORK" && pwd -P)"
cleanup() { rm -rf "$WORK"; }
trap cleanup EXIT
REV=3f213e8993ca792c3e6f8958c92ab27eae78eac5
git -C "$WORK" init -q
git -C "$WORK" fetch -q --depth 1 "${VERSE_OPENUTAU_SOURCE:-https://github.com/openutau/OpenUtau.git}" "$REV"
git -C "$WORK" checkout -q --detach FETCH_HEAD
test "$(git -C "$WORK" rev-parse HEAD)" = "$REV"
git -C "$WORK" apply --ignore-space-change "$ROOT/compat/openutau/clean-note-labels.patch"
git -C "$WORK" apply --ignore-space-change "$ROOT/compat/openutau/isolated-test-paths.patch"
cp "$ROOT/compat/openutau/NativeRealRenderProbe.cs" "$WORK/OpenUtau.Test/App/VerseRealRenderProbe.cs"
export VERSE_OPENUTAU_TEST_ROOT="$WORK/state"
export VERSE_RENDER_FIXTURES="$WORK/fixtures"
export VERSE_RENDER_PROBE="$ROOT/docs/local-contractions/native-bank-probe.json"
export DOTNET_CLI_TELEMETRY_OPTOUT=1 TESTINGPLATFORM_TELEMETRY_OPTOUT=1
mkdir -p "$VERSE_OPENUTAU_TEST_ROOT/data/Dependencies"
ln -s "$VERSE_RENDER_VOCODER" "$VERSE_OPENUTAU_TEST_ROOT/data/Dependencies/dsvocoder"
VERSE_SYNTH_RENDER_DIR="$VERSE_RENDER_FIXTURES" cargo test \
  --manifest-path "$ROOT/src-tauri/Cargo.toml" --locked --test multilingual_contractions \
  export_native_render_fixtures -- --ignored
dotnet test "$WORK/OpenUtau.Test/OpenUtau.Test.csproj" \
  --filter FullyQualifiedName~VerseRealRenderProbe --disable-build-servers \
  -p:EmbeddedResourceUseDependentUponConvention=false
cp "$VERSE_RENDER_FIXTURES/"*.ustx "$VERSE_RENDER_OUTPUT/"
