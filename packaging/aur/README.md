# AUR packages

The two packages published on the AUR, kept here so changes to them are
reviewed with the code:

- `surfboard`: the latest release, built from GitHub's tag tarball.
- `surfboard-git`: the latest commit on `master`.

Both build and lay out their files with `scripts/install.sh`, like the
local-tree `packaging/PKGBUILD` and a source install, so a new file or helper
needs no change here; a new dependency goes into all three PKGBUILDs.

## Testing

Build in a clean chroot (devtools), which also runs `check()` and namcap:

```sh
cd packaging/aur/surfboard-git
extra-x86_64-build
```

## Releasing a version

1. Tag `vX.Y.Z` on `master` and push the tag.
2. In `surfboard/`: set `pkgver`, reset `pkgrel=1`, then fill the checksum
   from GitHub's tarball and regenerate the metadata:

   ```sh
   updpkgsums
   makepkg --printsrcinfo > .SRCINFO
   ```

3. In `surfboard-git/`: run `makepkg -od` to refresh the recorded `pkgver`,
   then `makepkg --printsrcinfo > .SRCINFO`.
4. Build both in a clean chroot, commit here, then copy each `PKGBUILD` and
   `.SRCINFO` into its AUR clone (`ssh://aur@aur.archlinux.org/<name>.git`)
   and push.

A packaging-only fix bumps `pkgrel` instead of `pkgver`.
