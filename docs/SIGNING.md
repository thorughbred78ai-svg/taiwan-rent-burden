# Signing

Release binaries ship with SHA256SUMS and a cosign bundle. Verify:

```sh
cosign verify-blob --key cosign.pub --bundle taiwan-rent-burden-linux-x86_64.bundle taiwan-rent-burden-linux-x86_64
sha256sum -c SHA256SUMS
```

The private key is held offline by the maintainer and is never in this repository.
