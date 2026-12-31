{ pkgs, ... }:

let
  mukke = pkgs.callPackage ./package.nix { };
in
{
  home.packages = [ mukke ];

  systemd.user.services.mukke = {
    Unit.Description = "mukke player";
    Service = {
      ExecStart = "${mukke}/bin/mukke daemon";
      Restart = "on-failure";
    };
    Install.WantedBy = [ "default.target" ];
  };
}
