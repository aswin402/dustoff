#!/bin/bash
set -e

# Logo print
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
echo -e "\n\e[36m\e[1m🧹 dustoff\e[0m \e[35mv${VERSION}\e[0m • \e[2mSleek developer tool cache cleaner\e[0m\n"

echo "🔄 Updating dustoff globally..."

echo "🔨 Rebuilding dustoff in release mode..."
cargo build --release

echo "🚀 Replacing binary in $HOME/.local/bin/dustoff..."
if [ -f "target/release/dustoff" ]; then
    cp target/release/dustoff "$HOME/.local/bin/dustoff"
elif [ -f "../target/release/dustoff" ]; then
    cp ../target/release/dustoff "$HOME/.local/bin/dustoff"
else
    echo "Error: Could not find compiled binary in target/release/ or ../target/release/"
    exit 1
fi

chmod +x "$HOME/.local/bin/dustoff"

echo -e "\n\e[32m✔ Update successful! The new version of 'dustoff' is now active globally.\e[0m"
