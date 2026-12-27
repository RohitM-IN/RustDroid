# rd-vm

Virtual devices: a system is flashed into one of two slots, booted, and kept only if it reports
that the boot succeeded. The command is `rdvm`.

```sh
# In the development container, after scripts/build.sh.
scripts/rom.sh                                  # dist/rustdroid.rdrom
scripts/rdvm.sh create phone
scripts/rdvm.sh flash phone dist/rustdroid.rdrom
scripts/rdvm.sh boot phone                      # exit QEMU with Ctrl+A, X
scripts/rdvm.sh status phone
scripts/rdvm.sh rollback phone                  # back to the system before
```

- A device accepts ROMs only from the developer who signed the first one flashed into it.
- A flashed system is *pending* until a boot succeeds. After two boots without success it is
  dropped, and the device boots the system it had. Leaving QEMU before success counts as one.
- The data disk is copied before the first boot of a new system, and put back if that system
  fails. `rollback` after a successful upgrade keeps the data; `--restore-data` puts the copy back.
- `boot --until-ready` powers the device off as soon as the boot succeeds, for tests.

A device is a directory, `dist/devices/<name>/` (`RD_DEVICES` names another place). The slots are
chosen here, on the host: this stands for the workflow, not for a bootloader.

| File | Contents |
|---|---|
| `src/state.rs` | Which slot holds what, and what flashing, booting and rollback change |
| `src/device.rs` | The device's directory: writing slots and state so that a crash leaves them whole |
| `src/bin/rdvm.rs` | The command line, and running QEMU through `scripts/qemu.sh` |
