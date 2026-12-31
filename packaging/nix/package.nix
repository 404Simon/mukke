{
  lib,
  stdenvNoCC,
  fetchurl,
  autoPatchelfHook,
  makeWrapper,
  alsa-lib,
  fontconfig,
  libgcc,
  libxkbcommon,
  vulkan-loader,
  wayland,
}:

let
  release = lib.importJSON ./release.json;
in
stdenvNoCC.mkDerivation {
  pname = "mukke-desktop";
  inherit (release) version;

  src = fetchurl {
    inherit (release) hash;
    url = "https://github.com/404Simon/mukke/releases/download/v${release.version}/mukke-desktop-v${release.version}-linux-x86_64.tar.gz";
  };

  strictDeps = true;
  nativeBuildInputs = [
    autoPatchelfHook
    makeWrapper
  ];
  buildInputs = [
    alsa-lib
    libgcc
  ];

  installPhase = ''
    runHook preInstall
    install -Dm755 -t $out/bin mukke mukke-desktop
    install -Dm644 -t $out/share/applications mukke.desktop
    install -Dm644 -t $out/share/icons/hicolor/scalable/apps mukke.svg
    install -Dm644 -t $out/lib/systemd/user mukke.service
    substituteInPlace $out/lib/systemd/user/mukke.service --replace-fail 'ExecStart=mukke' "ExecStart=$out/bin/mukke"
    wrapProgram $out/bin/mukke-desktop --prefix LD_LIBRARY_PATH : ${
      lib.makeLibraryPath [
        fontconfig
        libxkbcommon
        vulkan-loader
        wayland
      ]
    }
    runHook postInstall
  '';

  meta = {
    description = "Background player, command line and desktop app for mukke";
    homepage = "https://github.com/404Simon/mukke";
    license = lib.licenses.mit;
    mainProgram = "mukke-desktop";
    platforms = [ "x86_64-linux" ];
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
  };
}
