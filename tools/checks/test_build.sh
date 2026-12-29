#!/usr/bin/env bash
# Only test-build's own content may be replaced, and only after success.
set -euo pipefail
mkdir -p "${CHECK_WORK:?run by tools/check}/tools"
cp tools/test-build "$CHECK_WORK/tools/"
cd "$CHECK_WORK"
git init -q
cat >tools/dev <<'EOF'
#!/usr/bin/env bash
set -eu
[[ $1 == release/build && $3 == --content-only && $4 == --out ]]
mkdir "$5"
echo "$2" >"$5/release.tsv"
[[ $2 != 42 ]]
EOF
chmod +x tools/dev
refuse() {
    if tools/test-build "$1" check content; then echo "revision $1 replaced the previous folder"; exit 1; fi
    grep -qx 41 check/release/release.tsv
    if compgen -G 'check/release.new.*' >/dev/null; then echo "temporary folder left over"; exit 1; fi
}
tools/test-build 41 check content
refuse 42
for item in game site server SHA256SUMS; do
    touch "check/release/$item"
    refuse 43
    rm "check/release/$item"
done
mv check/release/.test-build marker
refuse 43
mv marker check/release/.test-build
mv check/release original
ln -s ../original check/release
refuse 43
unlink check/release
mv original check/release
# A filesystem without directory exchange. Also fail the rename installing
# the completed build, leaving the previous folder available to restore.
mkdir bin
export REAL_MV
REAL_MV=$(command -v mv)
cat >bin/mv <<'EOF'
#!/usr/bin/env bash
[[ $2 != --exchange && $2 != */release.new.*/release ]] || exit 1
exec "$REAL_MV" "$@"
EOF
chmod +x bin/mv
PATH="$PWD/bin:$PATH" refuse 43
tools/test-build 43 check content
grep -qx 43 check/release/release.tsv
