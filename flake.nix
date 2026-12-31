{
  description = "mukke for the desktop";

  inputs.nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";

  outputs =
    { nixpkgs, ... }:
    {
      packages.x86_64-linux.default =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./packaging/nix/package.nix
          { };
      nixosModules.default = ./packaging/nix/nixos.nix;
      homeModules.default = ./packaging/nix/home-manager.nix;
    };
}
