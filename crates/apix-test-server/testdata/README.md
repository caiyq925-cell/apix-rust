# APIX test-only TLS fixtures

These files exist **only** for loopback HTTPS tests in `apix-test-server` (unit/integration tests
and desktop evidence). They are not real credentials and must never be used outside tests.

- `test-only-ca.pem` / `test-only-ca.der`: self-signed test root CA (`O=APIX TEST ONLY`,
  `CN=APIX Local Test CA`, `CA:TRUE`), valid 100 years from generation (2026-12-21 to 2126-11-27).
- `test-only-server.pem` / `test-only-server.der`: leaf certificate signed by the test CA
  (`CN=localhost`, SAN `DNS:localhost, IP:127.0.0.1`, EKU `serverAuth`).
- `test-only-server-key.pk8`: fixed PKCS#8 DER private key that belongs to the test-only leaf.
- Generated with OpenSSL 3.5.7 for `crates/apix-test-server`; no production trust store or
  runtime configuration points at these files.
