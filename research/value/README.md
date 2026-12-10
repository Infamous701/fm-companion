# Value estimate research

`fit.js` fits the value estimate for players who are not for sale (`models/fm27-value.json`); method, inputs and
accuracy are in `docs/value.md`. Node 22+ (`node:sqlite`); the database is opened read-only. Use a copy of a scanned
database, not the live one.

```
node --experimental-sqlite --no-warnings --max-old-space-size=8192 fit.js <scan.db> [out-model.json] [out-golden.json]
```

It prints the error on players at clubs left out of the fit and on not-for-sale players who had a value earlier in
the save, then fits on every valued player and writes the model and twelve golden rows for
`crates/fm-store/tests/value.rs`. About 40 seconds on a 213,000-player save.
