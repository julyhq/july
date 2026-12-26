# Signers

Who signed each release, as [GOVERNANCE.md](GOVERNANCE.md#releases) requires. A signer signs on their own machine, with an account they hold or are authorized to sign with; their credentials never go into this repository or its CI. When the account belongs to someone else, the Identity column also names the account holder.

| Release | Platform | Signer | Identity |
|---|---|---|---|
| 0.0.1 | macOS | none | unsigned |
| 0.0.1 | Windows | none | unsigned |
| 0.0.1 | Linux | none needed | covered by `SHA256SUMS` and the updater signature |
| 0.0.2 | macOS | none | unsigned |
| 0.0.2 | Windows | none | unsigned |
| 0.0.2 | Linux | none needed | covered by `SHA256SUMS` |
| 0.0.3 | macOS | none | unsigned |
| 0.0.3 | Windows | none | unsigned |
| 0.0.3 | Linux | none needed | covered by `SHA256SUMS` |

For macOS, the identity is the Apple Team ID. For Windows, it's the certificate's SHA-1 thumbprint.
