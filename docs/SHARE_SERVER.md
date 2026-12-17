# Share server contract

`netspeed-cli --share` can upload a result to a **result service** and print a
permalink. There is no built-in or default service: you choose the endpoint with
`--share-endpoint <URL>` or `share_endpoint` in the config file, and anyone can run
their own. This document is the contract such a service implements. It is a
specification, not a bundled server.

Without an endpoint, `--share` writes a self-contained local report instead (see
[Local report](#local-report-and-verification)). Nothing is uploaded or written
unless `--share` is passed.

## What the CLI does

| Command | Behavior |
|---|---|
| `--share` | Upload if an endpoint is configured; otherwise write a local report and say so. If the upload fails, write a local report and warn. |
| `--share=local` | Always write a local report. Never uploads. |
| `--share=url` | Upload, or fail. Rejected before the test starts if no endpoint is configured. |
| `--share-anonymize` | Redact IP, ISP, approximate location, server host and server distance **before** hashing. |
| `--share-sign-key <PATH>` | Sign the hash with an Ed25519 key. |

Before any upload the CLI prints what will leave the machine. The endpoint must use
`https` (plain `http` is accepted only for `localhost`, `127.0.0.0/8` and `::1`) and
must not contain credentials in the URL.

## Payload

The body of an upload is the **canonical JSON** of the payload, byte for byte. The
service must store and serve those exact bytes: the hash covers them.

```json
{
  "schema": "netspeed-share/1",
  "netspeed_cli_version": "0.14.0",
  "methodology_version": "2.0.0",
  "anonymized": false,
  "server_host": "speedtest.example.net",
  "client_isp": "Example ISP",
  "result": { "...": "the same object `--format json` prints" }
}
```

- `server_host` and `client_isp` are absent when `anonymized` is `true`. Inside
  `result`, `client_ip` is `null`, `client_location` is absent and
  `server.distance` is `null` in that case. The distance goes because, next to the
  server's name, it would place the client on a ring around a known city. The
  timestamp and the random per-run `test_id` are kept.
- `client_isp` is present only if speedtest.net reported one. **ASN is not
  collected.**
- `result` contains every metric of the run: `transport`, `termination_reason`,
  `sustained_bps`, `median_bps`, the `*_p90_bps`, `*_peak`, `sample_count`,
  `*_confidence`, latency fields, grades, the `server` object (id, name, sponsor,
  country, distance) and `timestamp` (UTC, ISO 8601). Field meanings are defined in
  [METHODOLOGY.md](METHODOLOGY.md).

### Canonical form

Both the CLI and the service rely on these rules, so the same result always has the
same bytes:

1. UTF-8, no insignificant whitespace.
2. Object keys sorted by Unicode code point at every depth.
3. Numbers exactly as the CLI printed them (shortest round-trip decimal form).
4. `"` `\` and control characters are escaped as JSON requires. In addition `<`,
   `>`, `&`, U+2028 and U+2029 are written as `<`, `>`, `&`,
   ` `, ` `, so the text is safe inside an HTML `<script>` block.

A service **must not re-serialize** the payload. Store the received bytes, and
verify them (below) before accepting.

### Hash and signature

- `hash` = lowercase hex SHA-256 of the canonical bytes.
- `signature` (optional) = Ed25519 (RFC 8032, pure) signature over the **64 ASCII
  bytes of the hex hash**, hex encoded (128 characters).
- `public key` = the raw 32-byte Ed25519 public key, hex encoded (64 characters).

A signature proves a holder of that key produced the report. It says nothing about
*who* the key belongs to: compare the key against one the signer published through a
channel you trust. Without a signature the hash only detects accidental change,
because anyone can recompute a hash after editing a report.

## Endpoints

### `POST /api/v1/results`

Request headers sent by the CLI:

| Header | Value |
|---|---|
| `Content-Type` | `application/json` |
| `X-Netspeed-Sha256` | Hex SHA-256 of the body |
| `X-Netspeed-Signature-Algorithm` | `ed25519` (only when signed) |
| `X-Netspeed-Signature` | Hex signature (only when signed) |
| `X-Netspeed-Public-Key` | Hex public key (only when signed) |

The service MUST:

1. Reject bodies larger than **64 KiB** with `413`. A real payload is under 16 KiB.
2. Recompute SHA-256 of the body and reject with `400` if it differs from
   `X-Netspeed-Sha256`.
3. Parse the body as JSON and require `schema` to be a version it understands;
   reject others with `422`.
4. If a signature is present, verify it and reject with `400` if invalid. Store only
   verified signatures.
5. Be **idempotent by hash**: uploading identical bytes returns the existing
   permalink (`200`) instead of creating a second record.

Success is `201 Created` (or `200` for a repeat) with:

```json
{ "id": "k3x9q2mfa7", "url": "https://share.example/r/k3x9q2mfa7" }
```

`url` must be an absolute `http(s)` URL. The CLI refuses anything else and refuses
responses over 16 KiB.

Recommended error statuses: `400` invalid hash or signature, `413` too large, `415`
wrong content type, `422` unsupported schema, `429` rate limited, `5xx` server
trouble. The CLI treats any non-2xx as a failed upload.

### `GET /r/<id>`: the permalink page

A stable, **read-only** HTML page that renders the result without the CLI. It must:

- show the metrics and the methodology version, linking to the methodology document;
- show the content hash and, if present, the signature and public key;
- include verification instructions (the local report's instructions are a good
  template), or embed the canonical bytes so a visitor can hash them;
- state that grades are heuristic interpretations and not provider-certified;
- avoid executing anything from the payload. Escape every value as HTML. Treat server
  names, sponsors and ISP strings as untrusted input.

The simplest correct page is the same HTML the CLI writes for `--share=local`, served
as stored.

### `GET /api/v1/results/<id>`

Returns the stored canonical bytes with `Content-Type: application/json`, unchanged.
Anyone can hash the response and compare with the page.

### Permalink stability

An id is never reused and its content never changes. A record is either available or
removed, never edited. Removal returns `410 Gone` rather than `404`.

## Storage model

Keep it boring. One record per hash:

| Field | Notes |
|---|---|
| `id` | Short random string, not derived from the content or the client |
| `hash` | SHA-256 hex; unique index (gives idempotency) |
| `body` | The canonical bytes, stored verbatim |
| `signature`, `public_key` | Optional, verified |
| `created_at` | Server clock, UTC |

A directory of files named by id with a SQLite index is enough for a community
instance. There is no user table: uploads are anonymous.

## Retention and privacy

Results can contain a public IP address, ISP and approximate location unless the
sender used `--share-anonymize`. Operators should:

- publish a **retention period** and enforce it. Recommended: delete after 365 days
  unless the operator states otherwise. Return `410` afterwards;
- offer a **takedown path** (contact address or issue tracker) and honor deletion
  requests;
- not log request bodies or client IPs beyond what abuse handling needs, and say what
  they keep;
- serve the pages with `Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'`
  and `X-Content-Type-Options: nosniff`;
- rate limit uploads per client address and cap total storage, since uploads are
  anonymous. A result carries no secrets, but it is free text from a stranger.

Because uploads are anonymous and unauthenticated, a result proves only that *someone*
produced those numbers. Treat permalinks as shared measurements, not as certified
evidence. Signed reports tie a result to a key, not to a verified identity.

## Local report and verification

`--share=local` writes `netspeed-<UTC time>-<8 hex of hash>.html`: one file, no
external assets, no scripts. The canonical payload sits on one line in
`<script type="application/json" id="netspeed-result">…</script>`, so verification
needs only standard tools.

**1. Check the hash** (must equal the SHA-256 shown in the report):

```sh
sed -n 's/.*id="netspeed-result">\(.*\)<\/script>.*/\1/p' report.html \
  | tr -d '\n' | shasum -a 256
```

**2. Check the signature** (OpenSSL 3 or later), using the hash, signature and public
key printed in the report:

```sh
printf '%s' "$HASH" > hash.txt
printf '%s' "$SIGNATURE_HEX" | xxd -r -p > sig.bin
printf '302a300506032b6570032100%s' "$PUBLIC_KEY_HEX" | xxd -r -p \
  | openssl pkey -pubin -inform DER -out signer.pub
openssl pkeyutl -verify -pubin -inkey signer.pub -rawin -in hash.txt -sigfile sig.bin
```

`Signature Verified Successfully` means the hash was signed by that key. The
`302a300506032b6570032100` prefix is the fixed DER header for an Ed25519 public key.

### Creating a signing key

```sh
openssl genpkey -algorithm ed25519 -out signing-key.pem   # keep private
openssl pkey -in signing-key.pem -pubout                  # publish this
netspeed-cli --share=local --share-sign-key signing-key.pem
```

The CLI reads the key file only to sign; it never uploads or prints it. Publish the
public key somewhere verifiers already trust (your website, a signed git tag, a
keyserver entry) so they can compare it with the key in a report.

## Minimal reference sketch

A conforming service is small. In pseudo-code:

```text
POST /api/v1/results
  body  = read(max 64 KiB)             else 413
  h     = sha256_hex(body)
  h == header("X-Netspeed-Sha256")     else 400
  doc   = json_parse(body)             else 400
  doc.schema == "netspeed-share/1"     else 422
  if signature headers: ed25519_verify(public_key, ascii(h), signature) else 400
  id    = lookup_id_by_hash(h) or store(new_random_id(), h, body, sig, key)
  respond 201 {"id": id, "url": BASE + "/r/" + id}

GET /r/<id>              -> render_html(stored body), or 410 if expired
GET /api/v1/results/<id> -> stored body verbatim, or 410 if expired
```

Run it behind TLS, with the retention job and rate limits above. The reference for
rendering is `src/share/report.rs` in this repository.
