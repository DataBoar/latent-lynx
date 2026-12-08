# M1 fix round 2 (PR #54). Review: .claude/revisao-cega/pr54-edef5340.md. Three code blockers, nothing else.
1. B1 scripts/release/package.sh:68: SHA256SUMS must hold the bare tarball name:
   (cd "$OUT_DIR" && sha256sum "$TAR_NAME" > SHA256SUMS). D1.2-9 in scripts/release/test.sh must copy tarball
   + SHA256SUMS to a fresh mktemp dir and run sha256sum -c THERE (RED first), and check the binary mode 0755 and
   the exact file list of the tarball.
2. B2 package.sh:7: set -euo pipefail. Add a test that a failing cp/tar makes package.sh exit non-zero.
3. B3 back to the design contract D1.2-10: package.sh FAILS if the output dir already exists; release.yml passes
   "$RUNNER_TEMP/dist" (not created beforehand); test.sh D1.2-10 expects failure on an existing dir.
Then: bash scripts/release/test.sh (0), zizmor --offline .github/workflows/release.yml (0),
LYNX_MODEL_DIR=$PWD/models/all-MiniLM-L6-v2 bash scripts/check-all.sh (0), lint-here (0).
Only package.sh, release.yml, test.sh. No commit/push/gh/network. Scratch only in mktemp + trap. No shell
experiments: edit the files, run test.sh. Done = table command -> exit code, git diff --stat.
