{
  lib,
  makeRustPlatform,
  rust-bin,
  fetchurl,
  linkFarm,
  cmake,
  makeWrapper,
  pkg-config,
  alsa-lib,
  fontconfig,
  libxkbcommon,
  vulkan-loader,
  wayland,
  zstd,
}:

let
  toolchain = (lib.importTOML ../../rust-toolchain.toml).toolchain.channel;
  rust = rust-bin.stable.${toolchain}.minimal;
  rustPlatform = makeRustPlatform {
    cargo = rust;
    rustc = rust;
  };
  font =
    path: hash:
    fetchurl {
      inherit hash;
      name = "font.ttf";
      url = "https://raw.githubusercontent.com/google/fonts/ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9/ofl/${path}";
    };
in
rustPlatform.buildRustPackage {
  pname = "mukke-desktop";
  version = (lib.importTOML ./Cargo.toml).workspace.package.version;

  src = lib.fileset.toSource {
    root = ../..;
    fileset = lib.fileset.unions [
      ../../Cargo.toml
      ../../crates
      ./Cargo.toml
      ./Cargo.lock
      ./core
      ./daemon
      ./gui
      ./linux/mukke.desktop
      ../web/public/icon.svg
    ];
  };
  cargoRoot = "apps/desktop";
  buildAndTestSubdir = "apps/desktop";
  cargoLock = {
    lockFile = ./Cargo.lock;
    outputHashes."rune-0.0.1" = "sha256-OvxY2V4a93JNwD0XG11O5oH7q+QPMhi4gRH4F5o54is=";
  };

  nativeBuildInputs = [
    cmake
    makeWrapper
    pkg-config
  ];
  buildInputs = [
    alsa-lib
    zstd
  ];
  dontUseCmakeConfigure = true;
  doCheck = false;

  env.MUKKE_FONTS = linkFarm "mukke-fonts" {
    "figtree.ttf" =
      font "figtree/Figtree%5Bwght%5D.ttf" "sha256-Jq09ubMf993mepH/UV0CLS9JXNUGWQaZzyZPC/5vtxQ=";
    "sofia.ttf" =
      font "sofiasansextracondensed/SofiaSansExtraCondensed%5Bwght%5D.ttf" "sha256-abQsiDrTNN70mwRP/6U5E1j2saZoJZ8Y/c3Av+hU/EU=";
  };

  postInstall = ''
    install -Dm644 -t $out/share/applications apps/desktop/linux/mukke.desktop
    install -Dm644 apps/web/public/icon.svg $out/share/icons/hicolor/scalable/apps/mukke.svg
    wrapProgram $out/bin/mukke-desktop --prefix LD_LIBRARY_PATH : ${
      lib.makeLibraryPath [
        fontconfig
        libxkbcommon
        vulkan-loader
        wayland
      ]
    }
  '';

  meta = {
    description = "Background player, command line and desktop app for mukke";
    homepage = "https://github.com/404Simon/mukke";
    license = lib.licenses.mit;
    mainProgram = "mukke-desktop";
    platforms = lib.platforms.linux;
  };
}
