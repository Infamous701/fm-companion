## Summary
<!-- What changed and why? -->

## Verification
- [ ] `cargo test --workspace` passes
- [ ] `npm test` and `npm run build` pass (from `app/`)
- [ ] TypeScript bindings regenerated if any `ts-rs` type changed (`$env:UPDATE_BINDINGS="1"; cargo test -p fm-app --test bindings`)
- [ ] Live FM27 check completed (or N/A — state what was/wasn't verified against the running game)
- [ ] Start-screen tips checked in `app/src/lib/tips.ts` (added/updated, or N/A)
- [ ] Root `fm-companion.db` untouched (all tests/scans used a scratch copy)
