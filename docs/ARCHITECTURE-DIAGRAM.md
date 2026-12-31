# Architecture diagrams

The system in pictures, from the whole to the parts. [ARCHITECTURE.md](ARCHITECTURE.md) says why
it is so; [IPC.md](IPC.md) has the wire format and every method.

Names without the `rustdroid.` prefix are IPC interfaces; `rd-*` names are crates and processes.

## 1. Layers

```mermaid
flowchart TB
    subgraph apps["Applications: sandboxed, one user each"]
        A["rd-files, rd-notes, rd-music, rd-clock, rd-calculator, rd-sketch, rd-info, installed packages"]
    end
    subgraph ui["System screens: one process each"]
        U["launcher, system-bars, lockscreen, keyboard, dialog, settings, themes"]
    end
    BR["rd-browser (Servo): own user, not sandboxed"]
    subgraph fw["Framework libraries"]
        F["rd-sdk, rd-ui, rd-service, rd-interfaces"]
    end
    subgraph svc["System services: one process and user each"]
        S["servicemanager, compositor, appmanager, packaged, permissiond and the rest (section 2)"]
    end
    subgraph base["Plumbing"]
        P["rd-ipc-core, rd-ipc-local, rd-buffer, rd-hal, rd-hal-linux, rd-alsa, rd-platform-linux"]
    end
    K["Linux kernel: DRM, evdev, ALSA, netlink, namespaces, seccomp"]
    H["QEMU x86-64 (virtio devices)"]

    apps --> fw
    ui --> fw
    BR --> fw
    fw -- "typed IPC over Unix sockets" --> svc
    svc --> base
    base --> K --> H
```

## 2. Processes

`rd-init` is PID 1. It starts each service from a TOML file, with its own user, and each
application through `rd-sandbox`.

```mermaid
flowchart LR
    INIT["rd-init, PID 1"]

    subgraph core["Core"]
        SM["servicemanager"]
        LOG["logd"]
        CFG["configd"]
        EV["eventd"]
    end
    subgraph scr["Screen and sound"]
        COMP["compositor<br/>rustdroid.window, lock"]
        AUD["audiod<br/>rustdroid.audio"]
    end
    subgraph applife["Applications"]
        AM["appmanager<br/>rustdroid.apps"]
        PKG["packaged<br/>rustdroid.packages"]
        PERM["permissiond<br/>rustdroid.permissions"]
        TIME["timed<br/>rustdroid.time"]
        NOTE["notifyd<br/>rustdroid.notifications"]
        IDX["indexd<br/>rustdroid.index"]
    end
    subgraph dev["Device"]
        NET["netd<br/>rustdroid.network"]
        STO["storaged<br/>rustdroid.storage"]
        PWR["powerd<br/>rustdroid.power"]
        SEN["sensord<br/>rustdroid.sensors"]
        HL["health"]
    end
    SHELL["System screens"]
    SB["rd-sandbox"]
    APP["Application"]

    INIT ==> core
    INIT ==> scr
    INIT ==> applife
    INIT ==> dev
    INIT ==> SHELL
    INIT ==> SB ==> APP

    AM -- "start, stop (init.sock)" --> INIT
    AM -- "which app is in front" --> COMP
    SHELL --> AM
    SHELL --> COMP
    APP --> COMP
    APP --> AM
```

Double lines are "starts"; single lines are calls. Test programs (`rd-probe`, `rd-probe-app`) and
`rd-hello-service` are left out.

## 3. Boot and supervision

```mermaid
flowchart TB
    A["Kernel unpacks the initramfs"] --> B["rd-init mounts /proc, /sys, /dev"]
    B --> C["Reads /etc/rustdroid/services/*.toml"]
    C --> D["Mounts /data, the SD card and the browser disk"]
    D --> E["Starts services in 'after' order"]
    E --> F["Each registers with the service manager"]
    F --> G["Compositor shows the logo, then the lock screen over home"]
    G --> H["rd-health: all registered, home drawn, nothing restarting"]
    H -- "virtio-serial" --> I["Host: boot successful"]
    E -. "a service exits" .-> R["Restart after 1 s, doubling to 30 s"]
    R -.-> E
```

## 4. A call between processes

```mermaid
sequenceDiagram
    participant C as Client
    participant M as servicemanager
    participant S as Service
    S->>M: Register(name, socket), repeated every second
    C->>M: Lookup(name)
    M-->>C: socket path in /run/rd
    C->>S: connect
    Note over S: reads the caller's user from the kernel (SO_PEERCRED)
    C->>S: Request(interface, version, method, body), up to 4 open files
    S-->>C: Response(body or error)
    opt subscription
        C->>S: Watch
        S-->>C: version number, again after every change
    end
```

## 5. From drawing to the screen, and back

```mermaid
flowchart LR
    subgraph app["A program with a window"]
        D["Canvas (rd-ui)"]
    end
    subgraph comp["rd-compositor"]
        W["Windows and stacking"]
        M["Motion: open, close, slide"]
        IN["Focus and input routing"]
    end
    FB["DRM/KMS, two buffers with page flips"]
    EVD["/dev/input (evdev)"]

    D -- "shared memory (rd-buffer) + Commit of the changed area" --> W
    W --> M --> FB
    EVD --> IN -- "NextEvents" --> app
```

Stacking, from the bottom: home, applications, keyboard, dialog, system bars, lock screen, a ringing alarm or timer.

## 6. Opening an application and asking permission

```mermaid
sequenceDiagram
    actor U as User
    participant L as launcher
    participant AM as appmanager
    participant I as rd-init
    participant SB as rd-sandbox
    participant A as Application
    participant P as permissiond
    participant D as dialog
    participant N as netd

    U->>L: taps an icon
    L->>AM: Open(id)
    AM->>I: Start(id)
    I->>SB: run as root
    SB->>A: confine, drop to the app's user, exec
    AM->>AM: tell the compositor it is in front
    D->>P: Wait (a standing request)
    A->>P: Request(network-state)
    P-->>D: the question
    D->>U: Allow always / one time / Don't allow
    U->>D: chooses
    D->>P: Decide
    A->>N: Interfaces
    N->>P: Check(user, network-state)
    P-->>N: yes or no
    N-->>A: answer, or refusal
```

## 7. Security boundaries

```mermaid
flowchart TB
    subgraph root["root"]
        INIT["rd-init"]
    end
    subgraph system["System users: separated by user ID, trusted with each other"]
        S["Services and system screens"]
        BR["rd-browser: opens web pages, no sandbox"]
    end
    subgraph box["Sandbox, for each installed application"]
        FS["Own file tree: /app, fonts, service sockets read-only; /data writable, not executable"]
        NS["Own mount, network, IPC and host name namespaces"]
        SC["seccomp allowlist, no_new_privs, Unix sockets only"]
        LIM["64 files, 64 processes, 512 MiB"]
    end
    SHARED["/shared and /sdcard: only if the manifest asks"]

    INIT --> system
    INIT --> box
    box -- "IPC, checked by user ID and permission" --> system
    box -.-> SHARED
```

## 8. Storage

```mermaid
flowchart LR
    RAM["initramfs, in memory<br/>/usr/bin, /etc, /usr/share"]
    subgraph data["/data (virtio disk, kept)"]
        APPS["apps: installed programs, written by packaged only"]
        AD["appdata/ID: each app's own"]
        SH["shared"]
        SV["rd-NAME: a service's private directory"]
    end
    CARD["/sdcard (FAT, optional)"]
    BRD["/opt/browser (read-only disk)"]
    RUN["/run/rd: service sockets"]
```

## 9. Crates

Arrows point at what a crate is built on. Groups of similar crates are drawn once.

```mermaid
flowchart BT
    core["rd-ipc-core"]
    local["rd-ipc-local"] --> core
    buf["rd-buffer"]
    local --> buf
    ifc["rd-interfaces"] --> core
    service["rd-service"] --> ifc
    service --> local
    ui["rd-ui"] --> service
    ui --> buf
    sdk["rd-sdk"] --> ui
    sdk --> service
    apps["application crates"] --> sdk
    screens["system screen crates"] --> ui
    screens --> service
    settings["rd-settings-* (one per section)"] --> kit["rd-settings-kit"] --> ui
    services["service crates"] --> service
    papi["rd-platform-api"]
    plin["rd-platform-linux"] --> papi
    init["rd-init"] --> plin
    init --> local
    hal["rd-hal"]
    hallin["rd-hal-linux"] --> hal
    services --> hallin
```

## 10. Building, testing and flashing

```mermaid
flowchart LR
    SRC["Source"] --> C["Build container<br/>Rust, Buildroot"]
    C --> K["rustdroid-kernel"]
    C --> R["rustdroid-initramfs.cpio.gz"]
    C --> B["rustdroid-browser.img"]
    K --> Q["qemu.sh: boot"]
    R --> Q
    B --> Q
    Q --> T["test-qemu.sh: drives the screen over QMP"]
    K --> ROM["rom.sh: signed .rdrom"]
    R --> ROM
    ROM --> VM["rdvm: two slots, rollback if the boot fails"]
```
