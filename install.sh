#!/bin/sh
# Gets the newest dyno for this computer.
#
#   curl -fsSL https://raw.githubusercontent.com/dyno-lang/dyno/main/install.sh | sh
#
# The release goes to ~/.dyno, with its examples and drivers, and
# ~/.local/bin/dyno is a link to the program in it. Run it again for a newer
# release: what an older one put in ~/.dyno is replaced.
#
#   DYNO_HOME      another place than ~/.dyno
#   DYNO_BIN       another place than ~/.local/bin for the link
#   DYNO_VERSION   a release such as v0.5.0, and not the newest

set -eu

# Everything is in a function, so that half a download does nothing.
main() {
    home=${DYNO_HOME:-$HOME/.dyno}
    bin=${DYNO_BIN:-$HOME/.local/bin}
    version=${DYNO_VERSION:-latest}

    system="$(uname -s) $(uname -m)"
    case $system in
        "Darwin arm64") name=dyno-macos-arm64 ;;
        "Linux x86_64") name=dyno-linux-x86_64 ;;
        "Linux aarch64" | "Linux arm64") name=dyno-linux-arm64 ;;
        *)
            echo "There is no dyno to download for $system." >&2
            echo "It builds from the source with Rust:" >&2
            echo "  cargo install --git https://github.com/dyno-lang/dyno" >&2
            exit 1
            ;;
    esac

    from=https://github.com/dyno-lang/dyno/releases
    if [ "$version" = latest ]; then
        url=$from/latest/download/$name.tar.gz
    else
        url=$from/download/$version/$name.tar.gz
    fi

    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$url" -o "$tmp/dyno.tar.gz" || failed=1
    elif command -v wget >/dev/null 2>&1; then
        wget -q "$url" -O "$tmp/dyno.tar.gz" || failed=1
    else
        echo "This needs curl or wget." >&2
        exit 1
    fi
    if [ "${failed:-}" ]; then
        echo "Could not get $url" >&2
        exit 1
    fi
    tar xzf "$tmp/dyno.tar.gz" -C "$tmp"

    mkdir -p "$home" "$bin"
    for f in "$tmp/$name"/*; do
        rm -rf "${home:?}/$(basename "$f")"
        mv "$f" "$home/"
    done
    ln -sf "$home/dyno" "$bin/dyno"

    echo "$("$home/dyno" -V) is in $home, and $bin/dyno is a link to it."

    # dyno turns a program into C, so `dyno run` needs a C compiler.
    case $system in
        Darwin*)
            if ! xcode-select -p >/dev/null 2>&1; then
                echo
                echo "There is no C compiler here yet. This gets Apple's:"
                echo "  xcode-select --install"
            fi
            ;;
        *)
            if ! command -v "${CC:-cc}" >/dev/null 2>&1; then
                echo
                echo "There is no C compiler here yet. dyno calls \`cc\`:"
                echo "gcc or clang from your package manager will do."
            fi
            ;;
    esac

    case ":$PATH:" in
        *":$bin:"*)
            found=$(command -v dyno || true)
            if [ "$found" != "$bin/dyno" ]; then
                echo
                echo "Another dyno comes first on your path: $found"
            fi
            ;;
        *)
            echo
            shell=${SHELL:-}
            case ${shell##*/} in
                fish)
                    echo "$bin is not on your path yet. This puts it there:"
                    echo "  fish_add_path $bin"
                    ;;
                zsh | bash)
                    rc=.${shell##*/}rc
                    # a Mac's terminal reads this one for bash
                    case "$system $rc" in Darwin*.bashrc) rc=.bash_profile ;; esac
                    echo "$bin is not on your path yet. Put this line in ~/$rc:"
                    echo "  export PATH=\"$bin:\$PATH\""
                    ;;
                *)
                    echo "$bin is not on your path yet. Your shell has to know:"
                    echo "  export PATH=\"$bin:\$PATH\""
                    ;;
            esac
            ;;
    esac

    echo
    echo "Try it:"
    echo "  dyno run $home/examples/arm.dy"
}

main
