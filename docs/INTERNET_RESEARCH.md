# Internet research

FibU can periodically ingest text from HTTPS URLs you register. The runner
uses the `curl` executable, which must be available on PATH. Internet access
must be enabled on the host or Kaggle notebook.

## Start

```sh
cargo build --release
./target/release/fibu harness add-url https://www.rfc-editor.org/rfc/rfc20.txt
./target/release/fibu harness research --cycles 1
./target/release/fibu harness list
./target/release/fibu data stats
```

Register additional sources with `harness add-url`. To run repeatedly
while the host is available, use

```sh
./target/release/fibu harness research --cycles 0 --interval-ms 60000
```

Stop with Ctrl+C. The default is one cycle. A cycle processes at most one
due source and up to 12 chunks. Large sources continue on later cycles.
The runner remembers progress in the harness file and restarts a source if
its content changes during intake. It refreshes completed sources after an
hour and retries failed fetches after a minute. It downloads the source
again for each page of chunks.

Stop the runner before changing registered sources. Use
`fibu harness remove-url <https-url>` to stop future fetches of a source.
Previously stored chunks remain in the data cloud.

## Scope

The current runner accepts UTF-8 plain text over HTTPS, up to 1 MiB per
response. Requests time out after 20 seconds. Redirects and HTML pages are
not ingested. Each accepted chunk carries the source URL. Existing validation
and duplicate checks run before storage. `harness run` also processes one
due URL alongside pending files.

The runner uses registered sources. It does not discover new URLs, verify
claims against independent sources, or automatically answer questions.
Source text can contain errors. Review provenance and evaluate retrieval
before treating it as reliable knowledge. Runtime depends on the host and
network availability. Run a single research writer at a time.
