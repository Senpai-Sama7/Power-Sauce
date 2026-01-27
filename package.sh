#!/bin/bash
set -e

# PowerSauce Packaging Script
# Uses Docker to build a standalone AppImage with all dependencies.

echo "⚡ PowerSauce Packager"
echo "======================"

# Check for Docker
if ! command -v docker &> /dev/null; then
    echo "Error: Docker is required for packaging."
    exit 1
fi

mkdir -p dist

echo "Building Docker image and AppImage..."
docker build -t powersauce-builder .

echo "Extracting AppImage..."
docker run --rm -v "$(pwd)/dist:/dist" powersauce-builder

echo ""
echo "✓ Packaging complete!"
echo "AppImage location: dist/PowerSauce-x86_64.AppImage"
echo "You can now run the AppImage from the dist/ folder."
