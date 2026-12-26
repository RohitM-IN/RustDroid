# rd-package

The application package format (`.rdpkg`): building, signing and checking. See [docs/PACKAGES.md](../../docs/PACKAGES.md).

| File | Contents |
|---|---|
| `src/lib.rs` | Building and verifying packages |
| `src/manifest.rs` | What an application says about itself |
| `src/bin/rd-pack.rs` | The command line tool, run on the developer's computer |
| `src/tests.rs` | Tests, including hostile packages |
