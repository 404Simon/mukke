{
  lib,
  pkgs,
  crane,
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
  craneLib = (crane.mkLib pkgs).overrideToolchain rust-bin.stable.${toolchain}.minimal;
  rune = lib.findFirst (package: package.name == "rune") null (lib.importTOML ./Cargo.lock).package;
  font =
    path: hash:
    fetchurl {
      inherit hash;
      name = "font.ttf";
      url = "https://raw.githubusercontent.com/google/fonts/ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9/ofl/${path}";
    };
  common = {
    pname = "mukke-desktop";
    version = (lib.importTOML ./Cargo.toml).workspace.package.version;
    strictDeps = true;
    doCheck = false;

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
        ./linux
        ../web/public/icon.svg
      ];
    };
    postUnpack = ''
      cd $sourceRoot/apps/desktop
      sourceRoot=.
    '';
    cargoToml = ./Cargo.toml;
    cargoLock = ./Cargo.lock;
    cargoVendorDir = craneLib.vendorCargoDeps {
      cargoLock = ./Cargo.lock;
      outputHashes.${rune.source} = "sha256-j56dSx7Mb//xRm0QlyvtA4ivHiamg5yG6zgoK210L5g=";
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
  };
in
craneLib.buildPackage (
  common
  // {
    cargoArtifacts = craneLib.buildDepsOnly (common // { cargoCheckCommand = "true"; });

    MUKKE_FONTS = linkFarm "mukke-fonts" {
      "figtree.ttf" =
        font "figtree/Figtree%5Bwght%5D.ttf" "sha256-Jq09ubMf993mepH/UV0CLS9JXNUGWQaZzyZPC/5vtxQ=";
      "sofia.ttf" =
        font "sofiasansextracondensed/SofiaSansExtraCondensed%5Bwght%5D.ttf" "sha256-abQsiDrTNN70mwRP/6U5E1j2saZoJZ8Y/c3Av+hU/EU=";
    };

    postInstall = ''
      install -Dm644 -t $out/share/applications linux/mukke.desktop
      install -Dm644 ../web/public/icon.svg $out/share/icons/hicolor/scalable/apps/mukke.svg
      install -Dm644 -t $out/lib/systemd/user linux/mukke.service
      substituteInPlace $out/lib/systemd/user/mukke.service --replace-fail 'ExecStart=mukke' "ExecStart=$out/bin/mukke"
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
)
