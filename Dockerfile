# Use a recent Ubuntu for GTK4 support
FROM ubuntu:24.04

# Avoid prompts
ENV DEBIAN_FRONTEND=noninteractive

# Install dependencies
RUN apt-get update && apt-get install -y \
    curl \
    build-essential \
    pkg-config \
    libgtk-4-dev \
    libgraphene-1.0-dev \
    libadwaita-1-dev \
    libdbus-1-dev \
    libxml2-dev \
    git \
    wget \
    file \
    fuse \
    libfuse2

# Install Rust
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
ENV PATH="/root/.cargo/bin:${PATH}"

# Install linuxdeploy and plugins
RUN wget https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage -O /usr/local/bin/linuxdeploy && \
    chmod +x /usr/local/bin/linuxdeploy

# Set up working directory
WORKDIR /app

# Copy source code
COPY . .

# Build release binaries
RUN cargo build --release --all-features

# Preparation for packaging
RUN mkdir -p /app/AppDir/usr/bin && \
    cp target/release/powersauce /app/AppDir/usr/bin/ && \
    cp target/release/powersauce-tui /app/AppDir/usr/bin/ && \
    cp target/release/powersauce-gui /app/AppDir/usr/bin/

# Set up desktop entry and icon
RUN mkdir -p /app/AppDir/usr/share/applications && \
    cp assets/powersauce.desktop /app/AppDir/usr/share/applications/ && \
    mkdir -p /app/AppDir/usr/share/icons/hicolor/scalable/apps && \
    cp assets/powersauce.svg /app/AppDir/usr/share/icons/hicolor/scalable/apps/

#Final packaging
ENV APPIMAGE_EXTRACT_AND_RUN=1

# Install linuxdeploy-plugin-gtk
RUN wget https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/master/linuxdeploy-plugin-gtk.sh -O /usr/local/bin/linuxdeploy-plugin-gtk && \
    chmod +x /usr/local/bin/linuxdeploy-plugin-gtk

CMD ["sh", "-c", "linuxdeploy --appdir /app/AppDir --plugin gtk --output appimage && cp PowerSauce*.AppImage /dist/"]
