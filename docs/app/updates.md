# Updates

The desktop app updates itself from [GitHub Releases](https://github.com/nahilus/Fishsticks/releases), which costs nothing and needs no server. The [browser version](https://nahilus.github.io/Fishsticks/) always loads the newest page, so it has none of this.

## What the person sees

1. When the app opens, it looks for a newer version. Offline, or with the newest version, nothing shows.
2. A small card says what is new. Nothing is downloaded before *Update* is pressed. The cross puts it off until the next start.
3. The download runs while they go on working.
4. The new version opens the next time the app starts, or at once with *Restart now*. A scene of bodies comes back as it was. A lab starts over, and a lesson ends, and the card says so.

The app sends nothing about the person or the computer. GitHub sees the address a request comes from, as with any download.

## How it works

`crates/update` finds, checks and installs. `crates/app/src/update.rs` is the card.

- **Finding.** The app reads `update.txt` from the release that GitHub marks as *latest*: the version, a SHA-256 and size for each file, and what is new. A release of something else, such as `search-model-1`, has no such file, so nothing is offered. GitHub's API is not used, because it answers only 60 times an hour for a whole school behind one address.
- **Trust.** `update.txt.minisig` signs the list, and the app holds the public key, `crates/update/key.pub`. A changed list, a changed file or an older version is refused.
- **Installing.** The new app is unpacked beside the old one, in `.fishsticks-update`. Then the old one is moved away and the new one takes its place. A program that runs can be moved on every system. If that fails, the old one is moved back.
- **Which programs look.** Only those built with `FISHSTICKS_RELEASE` set, as `tools/release/pack.sh` does. `cargo run` never replaces itself.

| Cannot update by itself | What it says |
| --- | --- |
| A folder that the person may not change | Offers the download page |
| A Mac app that was never moved out of Downloads, which runs from a hidden copy | Move it to Applications first |

`cargo test -p fs-update` updates a pretend app from a server on the same machine. `FISHSTICKS_UPDATES=http://localhost:8000` makes the real one look elsewhere. What it finds there must be signed too.

## Publishing a version

1. Raise `version` in `Cargo.toml` and add a part with that number to `NEWS.md`. Merge it into the default branch.
2. On GitHub, open *Actions → Desktop → Run workflow*, tick *Publish this version to everyone*, and run it.

It builds for Windows, Mac (both kinds in one app) and Linux, signs the list, and publishes when every file is there. Without the tick it only builds. After the release it also puts the browser version on GitHub Pages.

A release of anything else, such as a new search model, must have *Set as the latest release* off. Otherwise nobody is offered an update until the next version.

## The browser version

`tools/release/web.sh` builds the page with Trunk and puts the search model beside it, from the release `search-model-1`. The workflow *Web* publishes it to GitHub Pages at the end of every published version. Run it by hand to publish the page without a new desktop version.

Pages has to be on once: *Settings → Pages → Source: GitHub Actions*. Browsers may keep the old page for up to ten minutes. A link to a scene works on this address, since it holds the whole scene.

## The key

The secret `UPDATE_KEY` under *Settings → Secrets and variables → Actions* signs the list. Keep a copy somewhere safe and private, and never commit it. If it is lost, apps that people already have refuse every later version, and they must download the next one by hand.

To make a pair, with FILE outside the repository:

    cargo run -p fs-update --example key -- FILE

Put the text of FILE into the secret `UPDATE_KEY`, and commit `crates/update/key.pub`. Until both belong together, publishing stops with an error. Apps that hold an older key do not accept the new one, so do this once, before the first version is published.

## Not done

- The apps are not signed with a paid certificate, so Windows and Mac warn at the first start. Updates that the app installs itself are not marked as downloaded by a browser, so they should not bring the warning back.
- Linux builds are for 64-bit Intel and AMD, on Ubuntu 24.04 or anything as new.
