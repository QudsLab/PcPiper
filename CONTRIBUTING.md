# Contributing

Bug reports, ideas and code are all welcome.

## Tell us about a bug

Open an [issue](https://github.com/QudsLab/PcPiper/issues/new/choose) with your version of Windows, what you did, what you expected and what happened. Look through screenshots first: they can show app names, servers and folders. Never attach `whoisthere.db`; it holds your history.

Security problems go [here](SECURITY.md), not into an issue.

## Change the code

1. For anything large, open an issue first, so nobody works for nothing.
2. Fork, make a branch, and keep one change in one pull request.
3. Run `cargo test --workspace`. Some tests read your real hardware, so run them on Windows. What is new and more than small needs a test of its own in the same change.
   Then run `cargo clippy --workspace --all-targets -- -D warnings`; it has to stay silent.
4. Look at every page you changed at 1280 and at 1920 pixels, dark and light, and add a picture.

The most important rule is in [DESIGN.md](DESIGN.md): **simple first.** What few people need goes behind one settings button.

## Where things are

- `crates/core`: `win` asks Windows (`wall` blocks apps, `lan` finds devices), `engine` makes rates and history, `store` is the database, `vpn` runs WireSock, `relay`, `tor` and `ovpn` send apps through proxies, `fyre` runs ProxiFyre, `parts` fetches programs of others, `cloud` runs tunnels, `meet` gets to know devices, `disk` measures drives, `ipc` is the pipe between window and collector.
- `crates/ui`: everything that is seen, drawn with Slint and tiny-skia. It knows nothing of Windows, so a phone can use it too.
- `crates/model`: what core and window say to each other.
- `native`: the program: its windows, the installer (`setup.rs`), and example data for pictures (`demo.rs`, `PCPIPER_DEMO=1` in a debug build).
- `app`: the window before this one, with a browser in it. `native` still uses its `backend.rs`, `helper.rs` (the part with administrator rights), `icon.rs`, `space.rs` and `tunnels.rs`; the rest will go.

```powershell
cargo test --workspace
```

The test that blocks a program skips itself without administrator rights.

When a version has a problem that can not wait, the notes of the release that fixes it get the line `Every version before 0.0.4 updates itself to this one.` with its own number. Installed older versions on Windows then replace themselves within an hour or so. Use it only for that.

A debug build keeps its own data in `target\debug\data`.

New parts by others need a license that fits the GPL-3.0, and a line in [THIRD-PARTY.md](THIRD-PARTY.md). By sending a change you agree that it is published under the GPL-3.0 with the added terms in [NOTICE.md](NOTICE.md).
