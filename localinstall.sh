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

echo "🔨 Building dustoff in release mode..."
cargo build --release

echo "📂 Setting up installation directory..."
mkdir -p "$HOME/.local/bin"

echo "🚀 Installing dustoff to $HOME/.local/bin/dustoff..."
if [ -f "target/release/dustoff" ]; then
    cp target/release/dustoff "$HOME/.local/bin/dustoff"
elif [ -f "../target/release/dustoff" ]; then
    cp ../target/release/dustoff "$HOME/.local/bin/dustoff"
else
    echo "Error: Could not find compiled binary in target/release/ or ../target/release/"
    exit 1
fi

chmod +x "$HOME/.local/bin/dustoff"

# Check if ~/.local/bin is in PATH
if [[ ":$PATH:" == *":$HOME/.local/bin:"* ]]; then
    echo -e "\n\e[32m✔ Installation successful! You can now run 'dustoff' globally.\e[0m"
else
    echo -e "\n\e[33m⚠ Warning: $HOME/.local/bin is not in your PATH.\e[0m"
    echo -e "To run 'dustoff' globally, add the following line to your ~/.bashrc or ~/.zshrc:"
    echo -e "  \e[36mexport PATH=\"\$HOME/.local/bin:\$PATH\"\e[0m"
fi
