/* Extend the standard PE linker script. Only the implicit MinGW manifest
   conflicts with the manifest in the Tauri resource object. */
SECTIONS {
  /DISCARD/ : { *default-manifest.o(.rsrc) }
}
INSERT BEFORE .rsrc;
