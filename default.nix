# nix-build      -> ./result/bin/yetinanny
# nix-shell      -> cargo build / cargo run
{ pkgs ? import <nixpkgs> { } }:

let
  inherit (pkgs) lib;
  # winit and the GPU renderer load these with dlopen at runtime.
  runtimeLibs = with pkgs; [ libxkbcommon wayland libGL libx11 libxcursor libxi libxrandr ];
in
pkgs.rustPlatform.buildRustPackage {
  pname = "yetinanny";
  version = "2.0.0";

  src = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions [
      ./Cargo.toml
      ./Cargo.lock
      ./build.rs
      ./src
      ./ui
      ./lang
      ./usr/share/applications/yetinanny.desktop
      ./usr/share/icons/hicolor/scalable/apps/yetinanny.svg
    ];
  };
  cargoLock.lockFile = ./Cargo.lock;

  nativeBuildInputs = with pkgs; [ pkg-config makeWrapper ];
  buildInputs = with pkgs; [ fontconfig ];

  postInstall = ''
    cp -r usr/share $out/
    wrapProgram $out/bin/yetinanny \
      --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath runtimeLibs}
  '';

  shellHook = ''
    export LD_LIBRARY_PATH=${lib.makeLibraryPath runtimeLibs}''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}
  '';

  meta = {
    description = "Bloqueador de dominios de Yeti Linux";
    homepage = "https://github.com/LuckyToShine/yetinanny";
    license = lib.licenses.gpl3Plus;
    mainProgram = "yetinanny";
    platforms = lib.platforms.linux;
  };
}
