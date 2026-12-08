# M1 fix round (PR #54, branch tarefa/F0.3-candle-gate). Blind review found 7 blockers; full text:
# .claude/revisao-cega/pr54-291e61f0.md (read it first). Contract: docs/desenho/M1.2.md, M1.1.md, M1.4.md.

Fix, one increment at a time, each with its test RED first:
1. B1+B2 package.sh / release.yml: package.sh must accept the output dir the workflow creates; tarball keeps
   README.md AND models/README.md (models/ dir); staging dir outside the output dir; Release gets only the
   tarball + SHA256SUMS. Reproduce first with scripts/release/test.sh.
2. B3 release.yml per M1.2: GH_TOKEN only on the publish step (better: build job contents:read, publish job
   contents:write that runs no repo code); validate tag (check-tag.sh) BEFORE test/build; check the tag commit
   is in main (git merge-base --is-ancestor); no ${{ steps.*.outputs }} inside run: (pass via env:).
   zizmor .github/workflows/release.yml must report 0 findings.
3. B4: scripts/release/test.sh green (D1.2-3 must use a fixture CHANGELOG, not the real one; D1.2-12 must catch
   @v4 and include release.yml); add D1.2-13 (zizmor 0) and D1.2-14; add a "release scripts" step to
   scripts/check-all.sh that runs scripts/release/test.sh. Also add `--test aceitacao_m1_4 --lib` to the
   candle+weights step of check-all.sh (S7).
4. B7: tests/readme_scope.rs (D1.1-1..4), docs/ops/RELEASE.md and its README line, per M1.1.
5. Suggestions S1 (check-tag requires YYYY-MM-DD, escape dots), S2 (trap, create dir after validation),
   S3 (mktemp + trap; D1.2-11c builds with candle), S6 (tempdir in embed.rs test).
6. Gate: LYNX_MODEL_DIR=$PWD/models/all-MiniLM-L6-v2 bash scripts/check-all.sh (exit 0), lint-here (0),
   zizmor (0), bash scripts/release/test.sh (0).

Rules: only files the designs and this list name. No commit/push/tag/gh/network/installs/cargo update.
No git reset/checkout/restore/stash/clean. Scratch files only in mktemp outside the repo. Never weaken a test.
Done = table command -> real exit code, git diff --stat, git status -sb, what you did NOT verify.
