# Every tool the Makefile calls for, in the versions the project is made with. Its libraries are older than most systems', so what
# is built here runs almost anywhere. Godot's files are large: those that lie beside this one are taken if they are the right ones,
# the others fetched.
ARG RELEASE=https://github.com/godotengine/godot/releases/download/4.8-stable

FROM rust:1.97.1-bookworm AS check
RUN apt-get update && apt-get install --yes --no-install-recommends fontconfig python3 unzip && rm -rf /var/lib/apt/lists/* \
    && rustup component add clippy rustfmt
# The tests of all programs side by side, instead of one program after the other.
RUN curl -fsSLo /tmp/nextest https://get.nexte.st/0.9.154/linux && echo 4168dffaa1d41dd9490c7027e4f59fe654d0a139cebcc96bf418d42c7c4b0e31 /tmp/nextest \
    | sha256sum --check && tar -xzf /tmp/nextest -C /usr/local/bin && rm /tmp/nextest
# Whoever runs it, Godot keeps its things here.
ENV HOME=/tmp XDG_DATA_HOME=/opt/data
RUN mkdir -p -m 777 $XDG_DATA_HOME/godot
ARG RELEASE
RUN --mount=target=/here cd /usr/local/bin && cat > /tmp/sums <<'END' && ( cp /here/godot . && sha512sum --check /tmp/sums ) || \
    ( curl -fsSLo /tmp/zip $RELEASE/Godot_v4.8-stable_linux.x86_64.zip && unzip -p /tmp/zip > godot && rm /tmp/zip && chmod 755 godot && sha512sum --check /tmp/sums )
6d85ecb672228d38d829077729121e6f353bc1fefba60009524afcb833093b4a1f73ff27de118998f82fc2ae1c5a718fbfce3493f61ff1ac277c3714dcee7ee7  godot
END

# The same with what it takes to pack the game for Linux and Windows.
FROM check AS dist
RUN apt-get update && apt-get install --yes --no-install-recommends gcc-mingw-w64-x86-64 && rm -rf /var/lib/apt/lists/* \
    && rustup target add x86_64-pc-windows-gnu
WORKDIR $XDG_DATA_HOME/godot/export_templates/4.8.stable
ARG RELEASE
RUN --mount=target=/here cat > /tmp/sums <<'END' && ( cp /here/*_release* . && sha512sum --check /tmp/sums ) || \
    ( curl -fsSLo /tmp/zip $RELEASE/Godot_v4.8-stable_export_templates.tpz && unzip -oj /tmp/zip 'templates/linux_release.x86_64' 'templates/windows_release_x86_64.exe' \
    && rm /tmp/zip && sha512sum --check /tmp/sums )
99a8b13e67aac2ff408fb51efb272c9bab3508f9916f8c3b355cd10fe19e127a20328d2c7dd13c0dc14dd8dcd6d34068f58f37a8c1ab940ba7afacbff7e176bf  linux_release.x86_64
6bbdc992fb55e3a318fc557a9db7df25a7255052588abaf1baf11e16218c14e6a8389431e80397306926504fc7dd5d585b5ba97153aee69e5505b2e4d7ae4a0d  windows_release_x86_64.exe
END
RUN echo 4.8.stable > version.txt
