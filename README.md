<img src="docs/media/banners/header.png" width="100%" alt="Surfboard: the most powerful dock ever for KDE Plasma">

Surfboard is the most advanced dock ever for KDE Plasma on Wayland.

<p align="center">
  <a href="docs/development.md#architecture"><img src="https://shieldcn.dev/badge/built%20with-Rust-000000.svg?logo=rust&logoColor=fff&variant=branded&brand=rust" alt="Built with Rust"></a>
  <a href="docs/development.md#architecture"><img src="https://shieldcn.dev/badge/interface-QML-41CD52.svg?logo=qt&logoColor=fff&variant=branded&brand=qt" alt="Interface in QML"></a>
  <a href="#requirements"><img src="https://shieldcn.dev/badge/made%20for-KDE%20Plasma%206-1D99F3.svg?logo=kdeplasma&logoColor=fff&variant=branded&brand=kdeplasma" alt="Made for KDE Plasma 6"></a>
  <a href="LICENSE"><img src="https://shieldcn.dev/badge/license-GPL--3.0-A42E2B.svg?logo=gnu&logoColor=fff&variant=branded&brand=gnu" alt="License: GPL-3.0-or-later"></a>
  <a href="https://github.com/Rudraksh88/surfboard/releases/latest"><img src="https://shieldcn.dev/github/release/Rudraksh88/surfboard.svg?label=release&variant=branded" alt="Latest release"></a>
  <a href="https://github.com/Rudraksh88/surfboard/stargazers"><img src="https://shieldcn.dev/github/stars/Rudraksh88/surfboard.svg?label=stars&variant=branded" alt="GitHub stars"></a>
</p>

<p align="center">
  <a href="#what-it-does">What it does</a> ·
  <a href="#under-the-hood">Under the hood</a> ·
  <a href="#requirements">Requirements</a> ·
  <a href="#installing">Installing</a> ·
  <a href="#using-it">Using it</a> ·
  <a href="#updating">Updating</a>
  <br>
  <a href="#uninstalling">Uninstalling</a> ·
  <a href="#troubleshooting">Troubleshooting</a> ·
  <a href="#limitations">Limitations</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="#contributing">Contributing</a> ·
  <a href="#support">Support</a> ·
  <a href="#ai-disclosure">AI disclosure</a> ·
  <a href="#license">License</a>
</p>

<!-- Video (magnification): on github.com, edit this file and drag
     ~/Desktop/surfboard-demo/web/dock-zoom.mp4 onto this line; GitHub turns it into a player. -->

<a id="what-it-does"></a><img src="docs/media/banners/section-what-it-does.webp" width="100%" alt="What it does">

Well, it launches apps with a bounce, just like the other OS, minus the whackOS-ness. It's the dock you've always wanted. Your wish to get thatOS's dock and all those Liquid Gl*ss shenanigans are now fulfilled. **It's the World's Most Advanced Dock Ever™**. Alright, let's get straight to the point, it does the following and some more:
- Pin apps and folders. Apps are grouped by default (badge is for multiple windows)
- Folders have Stacks like thatOS. Fan and Grid stacks (with sorting)
- Window Previews
- Hell lot of customizability
- Pin a folder with .desktop launchers, and they function like Launchpad. Fun, ain't it?
- Visibility behavior modes - Always visible, Windows go below, Dodged, Auto Hide.
- Liquid Glass
- Custom icon + name overrides for pins
- Backup, Restore and Export dock config and pins
- Native look and feel (Qt)
- Backend in Rust (now you want it right?)
- Lactose free, Gluten free and Vegan

There's so much more, just install and find out


<p align="center">
  <img src="docs/media/window-previews.webp" width="100%" alt="Hovering a browser with two windows shows both as live previews above its dock icon">
</p>

<!-- Video (launching apps): on github.com, edit this file and drag
     ~/Desktop/surfboard-demo/web/app-bounce-anim.mp4 onto this line; GitHub turns it into a player. -->

Pin a folder and it becomes a stack. Click it and its files fan out above the
dock, or open in a grid with search, sorting and multi-select. Images and
videos get real previews, and you can drag files straight out.

<p align="center">
  <img src="docs/media/grid-stacks.webp" width="55%" alt="A Downloads stack open as a grid of previews above the dock">
  <img src="docs/media/fan-stacks.webp" width="43%" alt="An Apps stack fanned out above the dock, each app with its name">
</p>

<!-- Video (folder stacks): on github.com, edit this file and drag
     ~/Desktop/surfboard-demo/web/grid-stack.mp4 onto this line; GitHub turns it into a player. -->

Right-click menus show: window controls, Move to Desktop,
playback controls when something is playing, places and drives for file
managers, and recent files.

<p align="center">
  <img src="docs/media/app-context-menu.webp" width="49%" alt="Brave's dock menu: new windows, its recent files, pin, name and icon actions, desktops and activities, and window controls">
  <img src="docs/media/dock-menu.webp" width="49%" alt="The dock's own menu: separators, recent files, dock style, launch animation, Manage (reload, restart, quit) and Settings">
</p>

The dock can stay visible and reserve its space, let windows go under it, move
out of their way, or hide until you reach the bottom edge. It floats above the
edge or sits flush against it.

Everything is set in a separate Settings window and applies as you change it.
Whole setups can be saved as presets and exported. Any pinned app can get its
own name and icon.

<p align="center">
  <img src="docs/media/dock-settings.webp" width="44%" alt="Surfboard Settings on its Appearance page, with the dock plate's glass controls">
  <img src="docs/media/name-icon-override.webp" width="54%" alt="The Edit dialog for a pinned app, with its name and a custom icon file">
</p>

Apps you start from the dock run as their own session services. Surfboard
doesn't collect anything about you ❤️.

<a id="under-the-hood"></a><img src="docs/media/banners/section-under-the-hood.webp" width="100%" alt="Under the hood">

A dock is on screen all day, so it has to feel instant and stay out of your
machine's way. Here's how Surfboard manages both:

- **At your display's refresh rate.** Magnification, bounces and slides run on
  one frame clock at the screen's own rate: 120 frames a second on a 120&nbsp;Hz
  display.
- **Drawn on the GPU.** The dock, its stacks and Settings are Qt Quick scenes,
  run by [Quickshell](https://git.outfoxxed.me/quickshell/quickshell). While an
  icon magnifies, the GPU samples a full-size, mipmapped copy of it,
  so it stays smooth at every size in between; at rest, and once the zoom
  settles, each icon is an exact raster on the screen's pixel grid, never
  blurred. KWin draws the blur behind the glass.
- **Light on memory.** Without a folder pin, the stacks runtime doesn't run at
  all and the dock with all its helpers hovers around 180&nbsp;MiB (proportional
  set size); with one, a stack is kept warm so it opens at once, which brings
  it to about 250&nbsp;MiB. The Rust host itself is about 20&nbsp;MiB. Settings and the
  dialogs run as processes of their own and give their memory back when they
  close. `scripts/surfboard-mem --watch` shows it all live.
- **Small.** The whole install is about 22&nbsp;MiB: the Rust host, its C++ helpers
  and the stacks runtime.

<p align="center">
  <img src="docs/media/memory-dashboard.webp" width="100%" alt="scripts/surfboard-mem --watch: seven Surfboard processes with a folder stack warm, 245 MiB proportional set size in all">
</p>

<a id="requirements"></a><img src="docs/media/banners/section-requirements.webp" width="100%" alt="Requirements">

You need a KDE Plasma 6 session on Wayland. Surfboard relies on KWin's own
protocols, so X11, GNOME, Hyprland and the rest won't work.

I develop and daily drive it on Arch Linux with Plasma 6.8, Qt 6.12, GTK
4.24 and Quickshell 0.3.2. It also builds and passes its tests on Fedora 44,
openSUSE Tumbleweed and Debian testing, from their own packages (Plasma 6.7
and 6.8, Qt 6.11 and 6.12). Ubuntu 26.04 isn't there yet; it's planned.

For the glass to look right you also need [Better Blur RX](#better-blur-rx),
below. FFmpeg is optional and gives video previews in stacks.

<a id="installing"></a><img src="docs/media/banners/section-installing.webp" width="100%" alt="Installing">

### Arch Linux

AUR packages are ready and go up as soon as the AUR takes new accounts again.
For now, build the package from a clone (makepkg installs what it needs):

```sh
git clone https://github.com/Rudraksh88/surfboard.git
cd surfboard/packaging
makepkg -si
```

Then turn it on. This also starts it at every login:

```sh
systemctl --user enable --now surfboard
```

The dock lives at the bottom of the screen, so if your Plasma panel is there
too, move it to another edge or set it to auto-hide.

### Other distributions

No packages yet, so it installs from source. [docs/install.md](docs/install.md)
has the packages to install first on Fedora, openSUSE Tumbleweed and Debian
(and what to look for elsewhere). Then:

```sh
git clone https://github.com/Rudraksh88/surfboard.git
cd surfboard
scripts/install.sh
systemctl --user enable --now surfboard
```

The script checks what's missing before it builds, builds as you, and asks for
`sudo` only to copy the result into `/usr/local`. Run it as yourself, not with
`sudo`. `scripts/install.sh --prefix ~/.local` installs for your user alone,
without `sudo`.

Flatpak, AppImage and Snap are out. A dock needs window management rights from
KWin, starts apps on the host and runs as a session service, which is exactly
what a sandbox is there to prevent.

<a id="better-blur-rx"></a>

### Better Blur RX (a must)

[Better Blur RX](https://github.com/Rudraksh88/better-blur-rx) is a KWin blur
effect I maintain alongside Surfboard, and its README has the steps to install
it. Surfboard still runs on KWin's own Blur effect, but it doesn't look right:
KWin blurs a region made of whole-pixel rectangles, so the glass behind the
dock, tooltips, menus and popups gets hard, staircased corners instead of
their smooth squircles, and the Fan stack's labels sit in hard, blocky patches
of blur. Better Blur RX blurs those exact shapes with clean antialiased edges,
turns the indicator dots and labels dark over bright wallpapers, and fades a
tooltip's blur with the tooltip. Without it, keep menu and tooltip arrows off
(they are by default).

<a id="using-it"></a><img src="docs/media/banners/section-using-it.webp" width="100%" alt="Using it">

There's not much to write here; it's quite obvious and intuitive to use
already. Still, some obligatory text:

A new dock starts with your file manager, web browser and terminal, System
Settings, your Downloads as a stack, and the Trash.

Drag apps onto the dock to pin them, or use *Pin to Dock* in a running app's
right-click menu. Folders pin the same way, and Dolphin gets an *Add to Dock*
action for both.

<a id="updating"></a><img src="docs/media/banners/section-updating.webp" width="100%" alt="Updating">

Pull, rebuild, and restart the dock. On Arch:

```sh
git pull
cd packaging && makepkg -si
systemctl --user restart surfboard
```

Installed from source:

```sh
git pull
scripts/install.sh
systemctl --user restart surfboard
```

*Settings → Updates* shows which build you're running, and the command for it.

<a id="uninstalling"></a><img src="docs/media/banners/section-uninstalling.webp" width="100%" alt="Uninstalling">

On Arch:

```sh
systemctl --user disable --now surfboard
sudo pacman -R surfboard
```

Installed from source (add the `--prefix` you installed with, if any):

```sh
scripts/install.sh --uninstall
```

That leaves your settings, pins and presets in `~/.config/surfboard`, a bit of
state in `~/.local/state/surfboard`, and stack previews in
`~/.cache/surfboard`. Delete them for a clean slate.

<a id="troubleshooting"></a><img src="docs/media/banners/section-troubleshooting.webp" width="100%" alt="When something goes wrong">

The log is one command away: `journalctl --user -u surfboard -b`.

If the dock shows no windows, `surfboard --check-wm` tells you whether KWin is
handing it the window list. If stacks or Settings won't open,
`surfboard --stacks --check` looks over the files they need, and the dock
posts a notification saying what failed.

Either way, please [open an issue](https://github.com/Rudraksh88/surfboard/issues/new)
and include the log.

<a id="limitations"></a><img src="docs/media/banners/section-limitations.webp" width="100%" alt="Limitations">

For now the dock only sits on the bottom edge, on one screen (whichever one
KWin gives it). It's English only. It's packaged for Arch only, installs from
source elsewhere, and doesn't build on Ubuntu 26.04 yet.

It doesn't fully support Plasma's Activities yet: the dock is currently shared
across activities.

<a id="roadmap"></a><img src="docs/media/banners/section-roadmap.webp" width="100%" alt="Roadmap">

Planned, in no particular order:

- **The dock on any edge**: top, left and right, not just the bottom.
- **More than one screen**: a dock on each monitor, or on the one you choose.
- **Window matching rules**: regular expressions that tie a window to a
  launcher, so nvim, btop and other apps that run in a terminal get their own
  icon instead of the terminal's.
- **Providers**: a plugin framework for live icons that draw their own state,
  and for pins that aren't apps or folders.
- **Plasma Activities**: full support, instead of one dock shared by all of
  them.
- **More ways to install**: the AUR, Ubuntu 26.04, and packages for other
  distributions.
- **Translations**, so it isn't English only.

<a id="contributing"></a><img src="docs/media/banners/section-contributing.webp" width="100%" alt="Contributing">

Issues and pull requests are welcome. [docs/development.md](docs/development.md)
covers building, running from a checkout and the tests. The rest of `docs/` is
design notes.

<a id="support"></a><img src="docs/media/banners/section-support.webp" width="100%" alt="Support">

Surfboard is free and open source. If it's made your desktop a little nicer
and you'd like to give something back, sponsor it on GitHub, send anything
over UPI from India, or send crypto. Thank you!

<p align="center">
  <a href="https://github.com/sponsors/Rudraksh88"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/GitHub%20Sponsor.svg?variant=secondary&logo=githubsponsors&logoColor=DB61A2&mode=dark"><img src="https://shieldcn.dev/badge/GitHub%20Sponsor.svg?variant=secondary&logo=githubsponsors&logoColor=DB61A2&mode=light" alt="Sponsor on GitHub"></picture></a>
  <a href="#donate"><img src="https://shieldcn.dev/badge/UPI-India-12A098.svg?logo=lu:IndianRupee&logoColor=fff&variant=branded" alt="UPI"></a>
  <a href="#donate"><img src="https://shieldcn.dev/badge/Bitcoin-BTC-F7931A.svg?logo=bitcoin&logoColor=fff&variant=branded&brand=bitcoin" alt="Bitcoin"></a>
  <a href="#donate"><img src="https://shieldcn.dev/badge/Ethereum-ETH%20%C2%B7%20USDC%20%C2%B7%20USDT-627EEA.svg?logo=ethereum&logoColor=fff&variant=branded&brand=ethereum" alt="Ethereum, USDC and USDT"></a>
</p>

<div align="center">
<table>
  <tr>
    <td align="center"><img src="docs/media/upi-qr.png" width="160" alt="UPI QR code"><br>UPI (India)</td>
    <td align="center"><img src="docs/media/btc-qr.png" width="160" alt="Bitcoin QR code"><br>Bitcoin</td>
    <td align="center"><img src="docs/media/evm-qr.png" width="160" alt="Ethereum QR code"><br>Ethereum and stablecoins</td>
  </tr>
</table>
</div>

<a id="donate"></a>

- **UPI:** `rt.2000@yescred`
- **Bitcoin (BTC):** `bc1qfcnv9rf8e7hyrmrhjk2a590u956ph5755d3m4w`
- **ETH, USDC or USDT** on Ethereum, Base, Arbitrum or Optimism (not Tron or
  Solana): `0x845119A38e245B6C02549A64E56789039715bC87`

<a id="ai-disclosure"></a>

> [!NOTE]
> **AI/LLM disclosure**
>
> AI was used extensively while building Surfboard, mainly Claude Opus,
> Astra and Sol. They helped to compare approaches, write code and tests,
> build and run simulations and test rigs, and handle routine developmental
> chores.

<a id="license"></a><img src="docs/media/banners/section-license.webp" width="100%" alt="License">

GPL-3.0-or-later ([LICENSE](LICENSE)). The Lucide icons in Settings are ISC
and MIT, one shader function by Inigo Quilez is MIT, and the screenshots are
CC BY 4.0; [REUSE.toml](REUSE.toml) has the details.
