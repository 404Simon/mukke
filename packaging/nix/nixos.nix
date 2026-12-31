{ pkgs, ... }:

let
  mukke = pkgs.callPackage ./package.nix { };
in
{
  environment.systemPackages = [ mukke ];
  systemd.packages = [ mukke ];
  systemd.user.services.mukke.wantedBy = [ "default.target" ];
}
