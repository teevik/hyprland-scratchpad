{ pkgs, ... }:
pkgs.rustPlatform.buildRustPackage {
  pname = "hyprland-scratchpad";
  version = "0.1.0";

  src = ./.;

  cargoLock = {
    lockFile = ./Cargo.lock;
    outputHashes = {
      "hyprland-0.4.0-beta.3" = "sha256-kP5V4q/KKUWXPfOeFhaSeVt8RMUXyMALoovuxM2r07o=";
    };
  };

  meta.mainProgram = "hyprland-scratchpad";
}
