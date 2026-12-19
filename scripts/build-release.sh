#!/bin/sh
# Builds a release of Operandi with the Cycles renderer on a Linux or
# Windows machine, and packages it:
#
#   Linux:   ~/Developer/Operandi-Builds/Operandi <branch> <commit> Linux.AppImage
#   Windows: ~/Developer/Operandi-Builds/Operandi <branch> <commit> Windows.zip
#            (run from Git Bash)
#
# macOS uses scripts/bundle-dev.sh instead. Machine setup is in
# docs/RELEASE_BUILDS.md. The first run downloads Cycles' library pack and
# builds Cycles (about an hour); later runs reuse both.
#
# OPERANDI_RELEASE_OUTPUT changes the output folder. The bundled Hydra renderer kit (Storm,
# scripts/build-hydra-helper.sh) goes where the app looks for bundled
# kits: kits/hydra beside Operandi.exe on Windows, usr/lib/operandi/kits/
# hydra in the Linux AppImage. OPERANDI_HYDRA=0 leaves it out.
set -eu
cd "$(dirname "$0")/.."

case "$(uname)" in
    Linux) PLATFORM=Linux ;;
    MINGW* | MSYS* | CYGWIN*) PLATFORM=Windows ;;
    *) echo "This script builds Linux and Windows releases; use scripts/bundle-dev.sh on macOS."; exit 1 ;;
esac
if [ "$PLATFORM" = Windows ] && ! command -v cmake >/dev/null 2>&1; then
    # Visual Studio Build Tools ship CMake but don't put it on the PATH.
    VSWHERE="/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe"
    if [ -x "$VSWHERE" ]; then
        VS="$(cygpath -u "$("$VSWHERE" -latest -products '*' -property installationPath | tr -d '\r')")"
        PATH="$VS/Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin:$PATH"
    fi
fi
for tool in git cargo cmake; do
    command -v "$tool" >/dev/null 2>&1 || { echo "$tool not found; see docs/RELEASE_BUILDS.md"; exit 1; }
done

COMMIT="$(git rev-parse --short HEAD)$(git diff --quiet HEAD || echo +)"
BRANCH="$(git rev-parse --abbrev-ref HEAD)"
[ "$BRANCH" = HEAD ] && BRANCH=detached
BRANCH="$(printf '%s' "${BRANCH#claude/}" | sed 's#^codex/##; s#/#-#g; s#[^A-Za-z0-9._-]#-#g')"
NAME="Operandi $BRANCH $COMMIT"
OUTPUT="${OPERANDI_RELEASE_OUTPUT:-$HOME/Developer/Operandi-Builds}"
mkdir -p "$OUTPUT"
# OPERANDI_CYCLES_OUT and CARGO_TARGET_DIR let a second build (the
# older-Linux container, scripts/build-release-container.sh) sit beside the
# normal one.
INSTALL="${OPERANDI_CYCLES_OUT:-development/cycles}/install"
TARGET="${CARGO_TARGET_DIR:-target}"
HYDRA_KIT="${OPERANDI_HYDRA_OUT:-development/hydra}/kit/hydra"

echo "== Python"
scripts/fetch-python.sh
PYTHON_INSTALL="$PWD/development/python/python"
PYO3_CONFIG_FILE="$PWD/development/python/pyo3-config.txt"
PY_MINOR=$(sed -n 's/^version=//p' "$PYO3_CONFIG_FILE")
PY_LIB_NAME=$(sed -n 's/^lib_name=//p' "$PYO3_CONFIG_FILE")
OPERANDI_PYTHON_BUILD_HOME="$PYTHON_INSTALL"
if [ "$PLATFORM" = Windows ]; then
    PYO3_CONFIG_FILE=$(cygpath -am "$PYO3_CONFIG_FILE")
    OPERANDI_PYTHON_BUILD_HOME=$(cygpath -am "$OPERANDI_PYTHON_BUILD_HOME")
fi
export PYO3_CONFIG_FILE OPERANDI_PYTHON_BUILD_HOME

require_python_file() {
    if [ ! -s "$1" ]; then
        echo "Packaged Python file is missing or empty: $1" >&2
        exit 1
    fi
}

echo "== Cycles"
scripts/build-cycles.sh

echo "== Operandi"
# Packaged builds keep settings in the user's own folders, not paths from
# this machine (app_environment.rs).
if [ -n "${OPERANDI_CYCLES_OUT:-}" ]; then
    OPERANDI_CYCLES_LIB_DIR="$PWD/$INSTALL/lib"
    export OPERANDI_CYCLES_LIB_DIR
fi
# 3D painting is always built in (2026-12-11). USD import and export
# (OpenUSD, scripts/build-usd.sh) are on for Linux and Windows too since
# 2026-12-19.
# Name Python explicitly: the default features don't decide.
# Rigid-body physics ships by default since 2026-12-09 (maintainer).
FEATURES=cycles,python,physics,usd
USD_INSTALL="${OPERANDI_USD_OUT:-development/usd}/install"
echo "== USD"
scripts/build-usd.sh
OPERANDI_USD_LIB_DIR="$PWD/$USD_INSTALL/lib"
[ "$PLATFORM" = Windows ] && OPERANDI_USD_LIB_DIR=$(cygpath -am "$OPERANDI_USD_LIB_DIR")
export OPERANDI_USD_LIB_DIR
set -- --no-default-features
echo "   features: $FEATURES"
# Crash reports show "cargo/..." and "~/...", not this machine's folders.
. scripts/remap-paths.sh
remap_build_paths
OPERANDI_MILESTONE1_PACKAGE=1 cargo build --locked --release -p operandi-app --features "$FEATURES" "$@"

STAGE="development/release/$NAME"
rm -rf "development/release"
mkdir -p "$STAGE"
LICENSES="$STAGE/licenses"
[ "$PLATFORM" = Linux ] && LICENSES="$STAGE/usr/share/licenses/operandi"
mkdir -p "$LICENSES"
cp LICENSE docs/DEPENDENCIES.md "$LICENSES/"
cp -R docs/licenses/. "$LICENSES/"
cp -R "$INSTALL/share/cycles/license" "$LICENSES/cycles-build"
mkdir -p "$LICENSES/python"
cp development/python/RELEASE "$LICENSES/python/"

if [ "$PLATFORM" = Windows ]; then
    cp "$TARGET"/release/operandi-app.exe "$STAGE/Operandi.exe"
    # Cycles and the libraries it loads (gather-cycles-libs.py put them all
    # in bin/).
    cp "$INSTALL"/bin/*.dll "$STAGE/"
    # Cycles' GPU kernels and kernel sources, found next to Operandi.exe
    # (operandi_cycles::resource_path).
    cp -R "$INSTALL/share/cycles" "$STAGE/cycles"
    # The USD bridge, OpenUSD and the DLLs it loads, with OpenUSD's plugin
    # descriptions in usd/ (usd_ms.dll finds them next to itself). Both
    # lists come from the same library pack, so a DLL in both is the same
    # file. Before Python's DLLs, so our Python wins if the pack has the
    # same one.
    cp "$USD_INSTALL"/bin/*.dll "$STAGE/"
    cp -R "$USD_INSTALL/bin/usd" "$STAGE/usd"
    cp "$PYTHON_INSTALL"/*.dll "$STAGE/"
    # The Microsoft C++ runtime, so the PC doesn't need the Visual C++
    # Redistributable installed. Use the build machine's CRT where it
    # overlaps with the copy in the Python distribution.
    VSWHERE="/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe"
    VS="$("$VSWHERE" -latest -products '*' -property installationPath | tr -d '\r')"
    VS="$(cygpath -u "$VS")"
    CRT="$(ls -d "$VS"/VC/Redist/MSVC/*/x64/Microsoft.VC14*.CRT 2>/dev/null | sort | tail -1)"
    [ -n "$CRT" ] || { echo "Visual C++ runtime folder not found under $VS/VC/Redist"; exit 1; }
    cp "$CRT"/*.dll "$STAGE/"
    # CPython's home is the executable folder. Keep the distribution's
    # layout so the Windows loader finds the runtime and Python finds its
    # native modules and their dependencies.
    cp -R "$PYTHON_INSTALL/Lib" "$PYTHON_INSTALL/DLLs" "$PYTHON_INSTALL/tcl" "$STAGE/"
    rm -rf "$STAGE/Lib/test" "$STAGE/Lib/site-packages"
    mkdir -p "$STAGE/Lib/site-packages"
    cp "$PYTHON_INSTALL/LICENSE.txt" "$LICENSES/python/"
    require_python_file "$STAGE/$PY_LIB_NAME.dll"
    require_python_file "$STAGE/python3.dll"
    require_python_file "$STAGE/Lib/encodings/__init__.py"
    env -u OPERANDI_PYTHON_HOME "$STAGE/Operandi.exe" --check-bundled-python
    # Writes a box to USD and reads it back with the bundled OpenUSD.
    "$STAGE/Operandi.exe" --check-bundled-usd
    # Leave out bytecode caches written while checking the staging folder.
    find "$STAGE/Lib" -name __pycache__ -type d -prune -exec rm -rf {} +
    # The bundled Hydra renderer kit (Storm). Its helper is a separate
    # Apache-2.0 program with its own OpenUSD DLLs beside it. The kit
    # build starts from an empty folder, so Mesa's software OpenGL (a
    # testing aid, kits/hydra/README.md) can't come along; the check
    # below makes sure.
    if [ "${OPERANDI_HYDRA:-1}" = 1 ]; then
        echo "== Hydra kit"
        scripts/build-hydra-helper.sh
        mkdir -p "$STAGE/kits"
        cp -R "$HYDRA_KIT" "$STAGE/kits/hydra"
        MESA="$(find "$STAGE/kits" \( -iname opengl32.dll -o -iname 'libgallium*' -o -iname 'libglapi*' \) | head -1)"
        [ -z "$MESA" ] || { echo "Mesa's $MESA must never ship; rebuild the kit."; exit 1; }
    fi
    ZIP="$OUTPUT/$NAME Windows.zip"
    rm -f "$ZIP"
    # Windows' own tar writes a standard zip (Compress-Archive in Windows
    # PowerShell 5 writes backslash paths other systems misread).
    (cd development/release && /c/Windows/System32/tar.exe -a -c -f "$(cygpath -w "$ZIP")" "$NAME")
    rm -rf development/release
    printf '%s\n' "$ZIP"
    exit 0
fi

# Linux: an AppImage, one file that runs on most distributions with this
# machine's glibc version or newer.
mkdir -p "$STAGE/usr/bin" "$STAGE/usr/lib"
cp "$TARGET"/release/operandi-app "$STAGE/usr/bin/operandi"
cp -P "$INSTALL"/lib/*.so* "$STAGE/usr/lib/"
# The USD bridge, OpenUSD and the libraries it loads. Both lists come from
# the same library pack, so a library in both is the same file. OpenUSD's
# plugin descriptions go in usr/lib/usd, next to libusd_ms, where it finds
# them on its own (operandi-usd ffi::plugin_folder names them too).
cp -P "$USD_INSTALL"/lib/*.so* "$STAGE/usr/lib/"
cp -R "$USD_INSTALL/lib/usd" "$STAGE/usr/lib/usd"
PY_RUNTIME="$STAGE/usr/lib/operandi/python/lib"
mkdir -p "$PY_RUNTIME"
# Keep libpython and lib-dynload in their original relative layout.
cp -P "$PYTHON_INSTALL"/lib/libpython*.so* "$PY_RUNTIME/"
cp -R "$PYTHON_INSTALL/lib/python$PY_MINOR" "$PY_RUNTIME/"
PY_STDLIB="$PY_RUNTIME/python$PY_MINOR"
rm -rf "$PY_STDLIB/test" "$PY_STDLIB/site-packages"
mkdir -p "$PY_STDLIB/site-packages"
cp "$PY_STDLIB/LICENSE.txt" "$LICENSES/python/"
require_python_file "$PY_RUNTIME/lib$PY_LIB_NAME.so.1.0"
require_python_file "$PY_STDLIB/encodings/__init__.py"
# Cycles' GPU kernels and kernel sources, found from usr/bin as
# ../share/cycles (operandi_cycles::resource_path).
mkdir -p "$STAGE/usr/share"
cp -R "$INSTALL/share/cycles" "$STAGE/usr/share/cycles"
# The bundled Hydra renderer kit (Storm): a separate Apache-2.0 helper
# with its own OpenUSD libraries in the kit's lib/ (its search path is
# $ORIGIN, so it never mixes with Cycles' copies in usr/lib). The helper
# opens the system's EGL and OpenGL at run time.
if [ "${OPERANDI_HYDRA:-1}" = 1 ]; then
    echo "== Hydra kit"
    scripts/build-hydra-helper.sh
    mkdir -p "$STAGE/usr/lib/operandi/kits"
    cp -R "$HYDRA_KIT" "$STAGE/usr/lib/operandi/kits/hydra"
fi
cat > "$STAGE/AppRun" <<EOF
#!/bin/sh
HERE="\$(dirname "\$(readlink -f "\$0")")"
export OPERANDI_DEV_TITLE="\${OPERANDI_DEV_TITLE:-$NAME}"
exec "\$HERE/usr/bin/operandi" "\$@"
EOF
chmod +x "$STAGE/AppRun"
env -u LD_LIBRARY_PATH -u OPERANDI_PYTHON_HOME "$STAGE/AppRun" --check-bundled-python
# Writes a box to USD and reads it back with the bundled OpenUSD.
env -u LD_LIBRARY_PATH -u OPERANDI_PYTHON_HOME "$STAGE/AppRun" --check-bundled-usd
find "$PY_STDLIB" -name __pycache__ -type d -prune -exec rm -rf {} +
cat > "$STAGE/operandi.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Operandi
Comment=Polygon modeler
Exec=operandi
Icon=operandi
Categories=Graphics;3DGraphics;
Terminal=false
EOF
cp assets/branding/operandi-dock-icon.png "$STAGE/operandi.png"
ln -s operandi.png "$STAGE/.DirIcon"
# The AppImage runtime (the small program at the front of the file that
# mounts the rest), downloaded once.
RUNTIME=development/appimage/runtime-x86_64
if [ ! -s "$RUNTIME" ]; then
    mkdir -p development/appimage
    curl -fsSL -o "$RUNTIME" \
        https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64
fi
command -v mksquashfs >/dev/null 2>&1 || { echo "mksquashfs not found (install squashfs-tools)"; exit 1; }
mksquashfs "$STAGE" development/release/fs.sqfs -root-owned -noappend -comp zstd -no-xattrs -quiet
IMAGE="$OUTPUT/$NAME Linux.AppImage"
cat "$RUNTIME" development/release/fs.sqfs > "$IMAGE"
chmod +x "$IMAGE"
rm -rf development/release
printf '%s\n' "$IMAGE"
