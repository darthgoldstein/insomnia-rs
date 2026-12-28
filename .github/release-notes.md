An early build for testing. Expect missing features, bugs and changes to the data format, so please do not use it
for real work or real credentials.

## Which file

| System                            | File                                                        |
| --------------------------------- | ----------------------------------------------------------- |
| macOS 11 or later, any Mac        | `macos-universal.dmg`                                       |
| Windows, installed                | `windows-setup.exe`                                         |
| Windows, portable                 | `windows-x86_64-portable.zip` or `windows-arm64-portable.zip` |
| Debian, Ubuntu                    | `linux-x86_64.deb` or `linux-aarch64.deb`                   |
| Fedora and other rpm systems      | `linux-x86_64.rpm` or `linux-aarch64.rpm`                   |
| Other Linux (no install needed)   | `linux-x86_64.AppImage` or `linux-aarch64.AppImage`         |

`x86_64` is for Intel and AMD processors; `arm64` and `aarch64` are for ARM. The Linux downloads need glibc 2.35 or
later (Ubuntu 22.04, Debian 12 or newer) and a Vulkan driver.

## These builds are not signed yet

- **macOS:** open the disk image and drag rustomnia to Applications. The first start is blocked. Open System
  Settings, choose Privacy & Security, and press **Open Anyway**.
- **Windows:** SmartScreen may show "Windows protected your PC". Choose **More info**, then **Run anyway**.
- **AppImage:** make it executable first with `chmod +x`.

## Checking a download

`SHA256SUMS` lists the checksum of every file. Each file also has a build provenance attestation:
`gh attestation verify <file> --repo darthgoldstein/insomnia-rs`.
