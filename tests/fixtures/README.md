TLS certificate and private key are disposable localhost test fixtures, generated for in-memory rustls negotiation tests. They are not production credentials. Regenerate together with openssl req -x509, a localhost SAN, and CA:FALSE before the certificate expires.

The `.pem.txt` names are deliberate: sandboxes and agent rules often hide `*.pem`, which stops the tests from compiling. Keep them when regenerating.
