#!/bin/bash
set -e

# Logo print
echo -e "\e[36m"
echo "  ______   __    __   ______   ________   ______   ________  ________ "
echo " /      \ /  |  /  | /      \ /        | /      \ /        |/        |"
echo "/$$$$$$  |$$ |  $$ |/$$$$$$  |$$$$$$$$/ /$$$$$$  |$$$$$$$$/ $$$$$$$$/ "
echo "$$ |  $$ |$$ |  $$ |$$ \__$$/    $$ |   $$ |  $$ |$$ |__    $$ |__    "
echo "$$ |  $$ |$$ |  $$ |$$      \    $$ |   $$ |  $$ |$$    |   $$    |   "
echo "$$ |  $$ |$$ |  $$ | $$$$$$  |   $$ |   $$ |  $$ |$$$$$/    $$$$$/    "
echo "$$ |__$$ |$$ \__$$ |/  \__$$ |   $$ |   $$ \__$$ |$$ |      $$ |      "
echo "$$    $$/ $$    $$/  $$    $$/   $$ |   $$    $$/ $$ |      $$ |      "
echo " $$$$$$/   $$$$$$/    $$$$$$/    $$/     $$$$$$/  $$/       $$/       "
echo -e "\n  Sleek & Blazing Fast Developer Tool Cache Cleaner for Linux\n\e[0m"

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
