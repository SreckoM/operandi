# Release builds for Windows and Linux

macOS builds come from `scripts/release-macos.sh` (signed and notarized), or
for testers from `scripts/bundle-dev.sh` on the Mac with
`OPERANDI_DEV_PROFILE=release` (its default `qa` profile is for QA only) and
`OPERANDI_CYCLES=1` for rendering. Windows and Linux builds with Cycles
rendering are built on a Windows and a Linux VM with one script,
`scripts/build-release.sh`. They can't be cross-compiled from the Mac:
Cycles' prebuilt Windows libraries only work with Microsoft's compiler.

The first build on a machine downloads Cycles' prebuilt libraries (several
GB) and compiles Cycles, about an hour. Later builds reuse both and take a
few minutes.

## Linux VM (Ubuntu 24.04, x86_64)

Set up once:

```bash
sudo apt update && sudo apt install -y build-essential git git-lfs cmake ninja-build python3 patchelf squashfs-tools curl
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
git lfs install
git clone <the Operandi repo URL> ~/Developer/Operandi
```

Each build:

```bash
cd ~/Developer/Operandi && git pull && scripts/build-release.sh
```

The result is `~/Developer/Operandi-Builds/Operandi <branch> <commit> Linux.AppImage`.
That AppImage only runs on distributions at least as new as the build
machine (its glibc). For one that runs almost everywhere (glibc 2.28: Ubuntu
20.04+, Fedora 29+, Bazzite, Debian 10+), build inside an older Linux with
podman instead (`sudo apt install -y podman` once):

```bash
cd ~/Developer/Operandi && git pull && scripts/build-release-container.sh
```

It builds in a Rocky Linux 8 container (`scripts/linux-build-container/`),
the same base Blender's own Linux builds use, and writes the same AppImage
name. Use this one for builds you hand to other people.

### Linux in WSL

The Windows build machine's WSL Debian can build the Linux test build
too, in the same container, instead of GitHub's machine
(`OPERANDI_LINUX_WSL=<user>@<windows machine> scripts/test-build.sh`).
Once, in that Debian:

```bash
sudo apt-get update && sudo apt-get install -y git git-lfs podman uidmap slirp4netns fuse-overlayfs
git clone https://github.com/operandi3d/operandi.git ~/Development/Operandi
```

`/etc/wsl.conf` should have `systemd=true` under `[boot]`. The checkout
lives on WSL's own disk (not `/mnt/c`), and keeps the container image, the
Cycles build and the Rust build between runs, so a test build only
rebuilds what changed. It shares the machine with the Windows build, which
runs at the same time.

## Windows VM (Windows 11 or Server 2022, x86_64)

Install once:

1. **Visual Studio 2022 Build Tools** (free, from visualstudio.microsoft.com,
   "Tools for Visual Studio"). In the installer tick **Desktop development
   with C++**; its defaults include the compiler, the Windows SDK and CMake.
2. **Git for Windows** (git-scm.com), defaults. It includes Git LFS and
   Git Bash.
3. **Python 3** (python.org). Tick "Add python.exe to PATH".
   The Cycles and Hydra build tools use this copy.
4. **Rust** (rustup.rs, `rustup-init.exe`), default options (MSVC).

Then in **Git Bash**:

```bash
git config --global core.longpaths true
git lfs install
git clone <the Operandi repo URL> ~/Developer/Operandi
```

Each build, in Git Bash:

```bash
cd ~/Developer/Operandi && git pull && scripts/build-release.sh
```

The result is `~/Developer/Operandi-Builds/Operandi <branch> <commit> Windows.zip`
(in `C:\Users\<you>\Developer\Operandi-Builds`). Unzip it anywhere and run
`Operandi.exe`. The build isn't signed, so Windows SmartScreen asks first
(More info > Run anyway).

## Verify bundled Python

The Windows ZIP and Linux AppImage use the same pinned CPython as macOS.
`scripts/build-release.sh` fetches and checks it, links Operandi through
`PYO3_CONFIG_FILE`, checks the required files, and starts the embedded
interpreter before packaging. The check prints `Bundled Python 3.13.18 OK`
followed by the package's Python home.

On Windows, run from the checkout under test in Git Bash:

```bash
out=$(mktemp -d)
system_path="$(cygpath -u "${SystemRoot:-C:/Windows}")/System32"
OPERANDI_RELEASE_OUTPUT="$out" scripts/build-release.sh &&
  mkdir "$out/unpacked" &&
  /c/Windows/System32/tar.exe -xf "$(cygpath -w "$out"/*.zip)" -C "$(cygpath -w "$out/unpacked")" &&
  (cd "$out/unpacked"/* &&
    env -u OPERANDI_PYTHON_HOME PATH="$system_path" ./Operandi.exe --check-bundled-python)
```

The reported home should be the folder with `Operandi.exe`, `python313.dll`,
`python3.dll`, `Lib`, `DLLs` and `Lib/site-packages`. Open that executable
and run `import ssl, sqlite3, operandi; print(ssl.OPENSSL_VERSION)` in
**System > Script Console**. Then enable the Python kit you want to check
and run one of its commands.

On Linux, build with `scripts/build-release-container.sh` or use its CI
artifact. From the folder with the AppImage, substitute its filename:

```bash
image="./Operandi Linux.AppImage"
chmod +x "$image"
env -u LD_LIBRARY_PATH -u OPERANDI_PYTHON_HOME "$image" --check-bundled-python
```

On a machine without FUSE, run `"$image" --appimage-extract` and pass
`--check-bundled-python` to `./squashfs-root/AppRun` with the same
environment. CI runs this extracted check before uploading the artifact.
The Python home is under `usr/lib/operandi/python` in the image.

## Notes

- Both machines need about 40 GB free, 16 GB of RAM, and 4+ cores.
- `development/cycles` holds the Cycles download and build; deleting it is
  safe and makes the next build start from scratch.
- Both builds carry the Hydra renderer kit (Storm) from
  `scripts/build-hydra-helper.sh`; `OPERANDI_HYDRA=0` leaves it out. The
  container build keeps its kit build in `development/hydra-rocky8`.
- GPU rendering: see below.

## GPU rendering

Cycles renders on the GPU when the build has the GPU's back end and the
computer has a card it supports; otherwise on the CPU. If a GPU render
fails (no kernel for that card, an old driver, out of graphics memory),
that render and the rest of the run fall back to the CPU, with the reason
printed on the console.

| Platform | Back ends | What users need |
|---|---|---|
| macOS | Metal | Apple silicon (nothing to install) |
| Linux | NVIDIA (CUDA; OptiX on RTX), AMD (HIP) | NVIDIA: the proprietary driver (R535 or newer for OptiX). AMD: the driver plus AMD's HIP runtime (ROCm 6.x, `libamdhip64`), as for Blender. |
| Windows | NVIDIA (CUDA; OptiX on RTX), AMD (HIP) | The normal NVIDIA or AMD (Adrenalin) driver |

`scripts/build-cycles.sh` switches CUDA and HIP on only when it finds
their compilers on the build machine, because it compiles the GPU
programs ("kernels") ahead of time for every supported card and ships
them in `share/cycles/lib` (the packages carry that folder: `usr/share/cycles`
in the AppImage, `cycles\` next to `Operandi.exe`). A back end whose
compiler is missing stays off, so a build never offers a GPU it can't
render on. `OPERANDI_CYCLES_GPU=require` makes a missing compiler an
error; the Linux container build sets it. Compiling the kernels takes a
long while the first time (roughly an hour per back end) and again only
when the pinned Cycles version changes.

- **Linux container build**: nothing to install; the container
  (`scripts/linux-build-container/`) carries nvcc (CUDA 12.9) and hipcc
  (ROCm 6.4).
- **Linux without the container**: install the CUDA Toolkit 12.x (nvcc)
  and ROCm's HIP SDK 6.x (hipcc), or leave them out for a CPU-only build.
- **Windows**: install NVIDIA's **CUDA Toolkit 12.9** (developer.nvidia.com,
  the compiler and headers are enough) and AMD's **HIP SDK for Windows 6.x**
  (the "AMD HIP SDK" page on amd.com). Both installers set `CUDA_PATH` and
  `HIP_PATH`, which the script uses.

No GPU is needed on the build machine: the compilers build kernels for
cards they don't see.

OptiX (NVIDIA's ray tracing cores on RTX cards) comes with CUDA: the
script downloads NVIDIA's OptiX headers (`optix-dev`, pinned to 8.0) into
`development/cycles/optix` once and compiles OptiX kernels with nvcc; the
driver supplies OptiX itself. When a card offers both, OptiX is used.
`OPERANDI_CYCLES_OPTIX=0` leaves it out.

Not built yet: HIP RT (AMD hardware ray tracing) and oneAPI (Intel Arc).

## Animation in test builds

Animation always shows, for new and existing users (there is no
preference for it any more; developers can hide it with
`OPERANDI_ANIMATION=0`, see SETUP.md, "Animation (always on)"). Python
scripting is built into the macOS, Windows and Linux test builds.
