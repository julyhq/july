# Signers

Who signed each release, as [GOVERNANCE.md](GOVERNANCE.md#releases) requires. A signer signs on their own machine with their own account; their credentials never go into this repository or its CI.

| Release | Platform | Signer | Identity |
|---|---|---|---|
| 0.0.1 | macOS | none | unsigned |
| 0.0.1 | Windows | none | unsigned |
| 0.0.1 | Linux | none needed | covered by `SHA256SUMS` and the updater signature |

For macOS, the identity is the Apple Team ID. For Windows, it's the certificate's SHA-1 thumbprint.
