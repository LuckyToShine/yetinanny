# Yeti Linux domain blocker. Import from configuration.nix:
#   imports = [ ./yetinanny/nixos-module.nix ];
#
# The yetinanny app edits /var/lib/yetinanny/blocked-domains (one domain per line). This module
# reads that file while the system is evaluated and turns each domain into /etc/hosts lines, so a
# change takes effect at the next `doas nixos-rebuild switch`. Reading a file outside the Nix
# store needs impure evaluation: fine with channels (Yeti's setup), refused by flakes.
{ lib, pkgs, ... }:

let
  file = "/var/lib/yetinanny/blocked-domains";
  lines = lib.optionals (builtins.pathExists file) (map lib.trim (lib.splitString "\n" (builtins.readFile file)));
  # The app writes only valid names; a hand-edited line must not inject anything else into /etc/hosts.
  domains = lib.filter (d: builtins.match "[A-Za-z0-9][A-Za-z0-9.-]*[A-Za-z0-9]" d != null) lines;
in
{
  environment.systemPackages = [ (import ./default.nix { inherit pkgs; }) ];

  # Admins (group wheel) edit the list without root; students cannot.
  systemd.tmpfiles.rules = [
    "d /var/lib/yetinanny 0775 root wheel -"
    "f ${file} 0664 root wheel -"
  ];

  networking.extraHosts = lib.concatMapStrings (d: ''
    0.0.0.0 ${d} # yetinanny
    :: ${d} # yetinanny
  '') domains;
}
