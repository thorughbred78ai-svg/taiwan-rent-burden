# Signing

Release binaries ship with a SHA256 file and a cosign bundle. Verify:

```sh
cosign verify-blob --key cosign.pub --bundle taiwan-rent-burden-linux-x86_64.bundle taiwan-rent-burden-linux-x86_64
sha256sum -c taiwan-rent-burden-linux-x86_64.sha256
```

The private key is held offline by the maintainer and is never in this repository.
