# Security & Data-Safety Policy

PhotoSort operates directly on personal photo and video libraries, so file integrity and path safety are treated as high-priority security boundaries.

## Guarantees

- **Local-only:** PhotoSort makes zero network requests and sends no telemetry.
- **Path-traversal & recursion guards:** Template expansion strips `..` and unsafe path characters; runs reject `source == destination` and destinations nested inside `source`.
- **Verified Safe Move & Undo:** Move operations verify matching BLAKE3 digests at the destination before removing any source file.

## Reporting a Vulnerability

If you discover a data-loss edge case, path-traversal issue, or security vulnerability:

1. **Do not** open a public issue with exploit details for unpatched issues.
2. Report it privately via GitHub Security Advisories on `aravindhms/photosort-enhanced`, including reproduction steps and your OS/version.
