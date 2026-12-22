# Krad Zirconite

Private test channel of Krad, one step before Beta. This repository follows the `beta` branch of
the public `joordih/krad-ade`; everything that exists only here lives in this folder.

| Task | Command |
|---|---|
| Build the macOS app into `dist/zirconite` | `packaging/channels/zirconite/build.sh` |
| Build and publish a release in this repository, without CI | `packaging/channels/zirconite/release.sh "What changed"` |
| Bring in what is new in Beta | `git fetch upstream && git merge upstream/beta` |
| Regenerate the icons (Inkscape 1.2+, Pillow) | `python3 packaging/channels/zirconite/packaging/icon/generate_zirconite.py` |

`upstream` only reads: pushing to it is disabled. To move a tested change to Beta, commit it apart
from any Zirconite file and cherry-pick it from a checkout of `krad-ade`:

```bash
git fetch ../krad-zirconite main
git cherry-pick <commit>
git show --stat HEAD
git push origin beta
```

## CI

[`zirconite.yml`](../../../.github/workflows/zirconite.yml) builds the Apple Silicon app on every push
to `main` and keeps it for 14 days as an artifact of the run. To build every platform:

```bash
gh workflow run zirconite.yml -f platforms=All
```

macOS minutes cost ten times the Linux ones in a private repository. The workflows inherited from
Beta that also run on `main` (`Code quality` and `CodeQL`) are disabled in this repository's settings.
