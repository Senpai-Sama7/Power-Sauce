#!/bin/bash
# PowerSauce Installation Script
# Installs binaries and desktop integration files

set -e

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
CYAN='\033[0;36m'
NC='\033[0m' # No Color

echo -e "${CYAN}⚡ PowerSauce Installer${NC}"
echo "=========================="
echo ""

# Check if running from project directory
if [ ! -f "Cargo.toml" ]; then
    echo -e "${RED}Error: Please run this script from the PowerSauce project directory${NC}"
    exit 1
fi

DEST_DIR="${1:-$HOME/.local}"
BINDIR="$DEST_DIR/bin"
SHAREDIR="$DEST_DIR/share"
ICONDIR="$SHAREDIR/icons/hicolor/scalable/apps"
DESKTOPDIR="$SHAREDIR/applications"

echo -e "Installation prefix: ${YELLOW}$DEST_DIR${NC}"
echo ""

# Check GUI build dependencies (GTK4)
GUI_DEPS_OK=1
if ! command -v pkg-config &> /dev/null; then
    GUI_DEPS_OK=0
else
    pkg-config --exists gtk4 &> /dev/null || GUI_DEPS_OK=0
    pkg-config --exists graphene-gobject-1.0 &> /dev/null || GUI_DEPS_OK=0
fi

if [ "$GUI_DEPS_OK" = "0" ]; then
    echo -e "${YELLOW}GUI deps missing: GTK4 build requirements not found.${NC}"
    echo "To enable GUI builds, install:"
    echo "  sudo apt update && sudo apt install -y pkg-config libgtk-4-dev libgraphene-1.0-dev"
    echo ""
fi

# Build release binaries
echo -e "${CYAN}Building release binaries...${NC}"

# Build CLI
echo "  Building CLI..."
cargo build --release

TUI_BUILT=0
GUI_BUILT=0

# Build TUI if possible
echo "  Building TUI..."
if cargo build --release --features tui 2>/dev/null; then
    TUI_BUILT=1
else
    echo -e "  ${YELLOW}TUI dependencies not available, skipping...${NC}"
fi

# Build GUI if possible
echo "  Building GUI..."
if [ "$GUI_DEPS_OK" = "1" ]; then
    if cargo build --release --features gui 2>/dev/null; then
        GUI_BUILT=1
    else
        echo -e "  ${YELLOW}GTK4 build failed, skipping GUI...${NC}"
    fi
else
    echo -e "  ${YELLOW}GTK4 deps missing, skipping GUI...${NC}"
fi

echo ""
echo -e "${CYAN}Installing files...${NC}"

# Create directories
mkdir -p "$BINDIR"

# Install CLI binary
echo "  Installing powersauce CLI..."
install -m 755 target/release/powersauce "$BINDIR/"

# Install TUI if built
if [ "$TUI_BUILT" = "1" ] && [ -f "target/release/powersauce-tui" ]; then
    echo "  Installing powersauce-tui..."
    install -m 755 target/release/powersauce-tui "$BINDIR/"
fi

# Install GUI if built
if [ "$GUI_BUILT" = "1" ] && [ -f "target/release/powersauce-gui" ]; then
    echo "  Installing powersauce-gui..."
    mkdir -p "$ICONDIR"
    mkdir -p "$DESKTOPDIR"
    
    install -m 755 target/release/powersauce-gui "$BINDIR/"
    
    # Install desktop entry
    echo "  Installing desktop entry..."
    # Replace both powersauce and powersauce-gui executables with absolute paths
    sed "s|Exec=powersauce|Exec=$BINDIR/powersauce|g" \
        assets/powersauce.desktop > "$DESKTOPDIR/powersauce.desktop"
    chmod 644 "$DESKTOPDIR/powersauce.desktop"
    
    # Install icon
    echo "  Installing icon..."
    install -m 644 assets/powersauce.svg "$ICONDIR/"
    
    # Update desktop database
    if command -v update-desktop-database &> /dev/null; then
        echo "  Updating desktop database..."
        update-desktop-database "$DESKTOPDIR" 2>/dev/null || true
    fi
    
    # Update icon cache
    if command -v gtk-update-icon-cache &> /dev/null; then
        echo "  Updating icon cache..."
        gtk-update-icon-cache -f -t "$SHAREDIR/icons/hicolor" 2>/dev/null || true
    fi
fi

echo ""
echo -e "${GREEN}✓ Installation complete!${NC}"
echo ""
echo "Installed components:"
echo -e "  ${CYAN}powersauce${NC}     - CLI tool"
[ "$TUI_BUILT" = "1" ] && echo -e "  ${CYAN}powersauce-tui${NC} - Terminal UI"
[ "$GUI_BUILT" = "1" ] && echo -e "  ${CYAN}powersauce-gui${NC} - Desktop application"

echo ""
echo "Please ensure $BINDIR is in your PATH."
