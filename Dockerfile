# Stage 1: Build reach-supervisor
FROM rust:1.94-bookworm AS builder

WORKDIR /build
COPY Cargo.toml Cargo.lock* ./
COPY crates/ crates/

RUN cargo build --release -p reach-supervisor -p reach-browserd

# Stage 2: Runtime
FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive
ENV DISPLAY=:99
ENV HOME=/home/sandbox

# apt mirror: the default resolvers on GitHub runners and on a WSL2 dev host
# return SERVFAIL for *.ubuntu.com (verified 2026-11-11), which breaks every
# apt-get below. mirrors.edge.kernel.org serves the same signed archive, and
# apt still verifies it against the Ubuntu keyring.
RUN sed -i 's#http://archive.ubuntu.com/ubuntu#http://mirrors.edge.kernel.org/ubuntu#g; s#http://security.ubuntu.com/ubuntu#http://mirrors.edge.kernel.org/ubuntu#g' \
    /etc/apt/sources.list.d/ubuntu.sources

# Layer 1: System deps — display, VNC, window manager, X11 tools, network
# debug tooling. The network tools (iproute2, net-tools, dnsutils, jq) are
# load-bearing for any agent that needs to introspect ports, sockets, or
# DNS from inside the sandbox. Without them, debugging "is chrome's CDP
# port actually listening?" requires apt-get inside a running container,
# which is slow and bloats the layer.
RUN apt-get update && apt-get install -y --no-install-recommends \
    xvfb \
    x11vnc \
    openbox \
    xdotool \
    scrot \
    xclip \
    x11-xserver-utils \
    fonts-noto-core \
    fonts-noto-mono \
    dbus-x11 \
    curl \
    wget \
    ca-certificates \
    gnupg \
    iproute2 \
    net-tools \
    dnsutils \
    iputils-ping \
    jq \
    procps \
    less \
    python3 \
    python3-pip \
    && rm -rf /var/lib/apt/lists/*

# Layer 2: Chrome dependencies (Playwright will provide the binary on both amd64 and arm64)
RUN apt-get update && apt-get install -y --no-install-recommends \
       libnss3 libatk1.0-0t64 libatk-bridge2.0-0t64 libcups2t64 libdrm2 \
       libxkbcommon0 libxcomposite1 libxdamage1 libxrandr2 libgbm1 \
       libpango-1.0-0 libcairo2 libasound2t64 libxshmfence1 \
    && rm -rf /var/lib/apt/lists/*

# Layer 3: Node.js + computer-use-mcp. npm is build-only: its bundled tar
# has HIGH CVEs, and tar 8 is not compatible with npm's Node stream API.
# Remove the installer after provisioning; the MCP executable runs with node.
RUN curl -fsSL https://deb.nodesource.com/setup_22.x | bash - \
    && apt-get install -y --no-install-recommends nodejs \
    && npm install -g npm@12.2.3 computer-use-mcp@2.0.0 \
    && npm --prefix /usr/lib/node_modules/computer-use-mcp install --omit=dev --no-save sharp@0.35.6 \
    && npm cache clean --force \
    && npm uninstall -g npm \
    && hash -r \
    && test ! -d /usr/lib/node_modules/npm \
    && ! command -v npm \
    && ! command -v npx \
    && rm -rf /home/sandbox/.npm /var/lib/apt/lists/*

ENV PLAYWRIGHT_BROWSERS_PATH=/opt/ms-playwright

# Layer 4: Playwright + Scrapling + websockify
ENV PLAYWRIGHT_BROWSERS_PATH=/opt/ms-playwright
RUN apt-get update && apt-get install -y --no-install-recommends libatomic1 \
    && rm -rf /var/lib/apt/lists/*
RUN pip install --break-system-packages \
    playwright \
    "scrapling[fetchers]" \
    websockify \
    && playwright install-deps chromium \
    && playwright install chromium \
    && rm -rf /var/lib/apt/lists/*
RUN scrapling install || true

# Playwright's layout changed (chrome-linux -> chrome-linux64), so locate the
# binary by name and fail the build if it is missing, instead of leaving a
# dangling symlink that only surfaces as a supervisor spawn error at runtime.
RUN CHROME="$(find /opt/ms-playwright -path '*/chromium-*/chrome-linux*/chrome' -type f | head -n 1)" \
    && test -x "$CHROME" \
    && ln -sf "$CHROME" /usr/bin/google-chrome-stable \
    && ln -sf "$CHROME" /usr/bin/google-chrome \
    && test -x /usr/bin/google-chrome

# Layer 5: noVNC
RUN git_url="https://github.com/novnc/noVNC.git" && \
    apt-get update && apt-get install -y --no-install-recommends git && \
    git clone --branch v1.5.0 --depth 1 $git_url /opt/noVNC && \
    git clone --branch v0.12.0 --depth 1 https://github.com/novnc/websockify /opt/noVNC/utils/websockify && \
    apt-get purge -y git && apt-get autoremove -y && rm -rf /var/lib/apt/lists/*

# Layer 6: reach-supervisor binary
COPY --from=builder /build/target/release/reach-supervisor /usr/local/bin/reach-supervisor
COPY --from=builder /build/target/release/reach-browserd /usr/local/bin/reach-browserd

COPY scripts/reach-chrome /usr/local/bin/reach-chrome
COPY scripts/reach-wallpaper /usr/local/bin/reach-wallpaper
COPY scripts/reach-home /usr/local/bin/reach-home
RUN chmod +x /usr/local/bin/reach-chrome /usr/local/bin/reach-wallpaper /usr/local/bin/reach-home \
    && mkdir -p /etc/chromium/policies/managed /opt/reach \
    && chmod -R a+rX /opt/ms-playwright
COPY assets/home.html /opt/reach/home.html
COPY assets/reach-banner.js /opt/noVNC/reach-banner.js
RUN chmod -R a+rX /opt/reach /opt/noVNC/reach-banner.js
COPY config/chrome-policies.json /etc/chromium/policies/managed/reach.json

# Layer 7: User + permissions + X11 socket dir
RUN useradd -m -s /bin/bash sandbox \
    && echo "sandbox ALL=(ALL) NOPASSWD: ALL" >> /etc/sudoers \
    && mkdir -p /tmp/.X11-unix \
    && chmod 1777 /tmp/.X11-unix

# Chrome policies — disable auto-updates, first-run
COPY config/chrome-policies.json /etc/opt/chrome/policies/managed/reach.json

# Openbox config
RUN mkdir -p /home/sandbox/.config/openbox
COPY config/openbox-rc.xml /home/sandbox/.config/openbox/rc.xml
RUN chown -R sandbox:sandbox /home/sandbox

USER sandbox
WORKDIR /home/sandbox

EXPOSE 5900 6080 8400

ENTRYPOINT ["reach-supervisor"]
