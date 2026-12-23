# Mind Cortex

Mind Cortex runs independent collection workers that share one persistent Uni-Mind index. The default allocation starts with 10 text, 10 image, 6 video and 3 audio workers. Workers run continuously until stopped. Discovery requests are paced together, while downloads and media analysis can overlap.

## Run

Use Rust 1.89 or newer and install `curl`. Install `ffmpeg` on PATH for perceptual media matching. Without FFmpeg, media is still collected using exact byte matching.

```sh
cargo build --release
./target/release/fibu cortex run
```

Stop with Ctrl+C. On Windows use `target/release/fibu.exe`. For a short test with fewer workers

```sh
./target/release/fibu cortex run --text 1 --image 1 --video 1 --audio 1 --cycles 1 --gap-ms 1000
./target/release/fibu cortex status
```

In a second terminal, run `./target/release/fibu cortex watch` to see worker phases and cycle counts update every two seconds.

Each worker performs one collection attempt per cycle. `--cycles 0` runs continuously, which is the default. `--interval-ms 60000` sets the wait after each attempt. `--gap-ms 1500` sets the minimum gap between discovery requests. `--max-mib 16` limits each downloaded media file. A source may be skipped when it exceeds the limit, lacks a license label, or does not match the requested type.

The continuous pool can move workers between enabled roles after enough recent observations. It combines accepted-item yield with human quality ratings and keeps at least one worker in each enabled role. Without ratings, scheduling relies on yield. Set `--adaptive 0` for fixed allocations. A worker count of zero disables that role. Each role supports up to 32 workers and the pool supports up to 64.

## Collection and Uni-Mind

Text comes from English and Bengali Wikipedia search results. Image, video and audio discovery uses Wikimedia Commons categories and persists its category cursors. Media and text retain source and license information. Review the linked source terms before reusing material.

Uni-Mind compares content fingerprints across workers. Exact copies share one stored blob and retain source attribution. Text similarity also checks numbers and a few English negation words. With FFmpeg, image and video matching compares low-resolution visual features, and audio matching compares short signal features. Similar items go into review. These heuristics can miss copies or flag unrelated content. They do not establish factual accuracy or copyright clearance.

Accepted text is also split into chunks and added to the existing FibU data cloud. Media is stored as original bytes in the Cortex archive. The Cosmos view can display imported text after syncing. Media analysis samples the beginning of clips and is not transcription, object recognition or live microphone/camera capture.

```sh
./target/release/fibu cortex review
./target/release/fibu cortex show <hash>
./target/release/fibu cortex rate <hash> good
./target/release/fibu cortex accept <hash>
./target/release/fibu cortex ingest
./target/release/fibu cortex export <hash> example.jpg
```

Export writes a companion `.credits.txt` file. Choose the appropriate extension for the original media. Accepting a review item makes it available for future matching. Run `ingest` to import accepted text after a review or interrupted run.

Use `rate <hash> good` or `rate <hash> bad` after checking the item. Ratings can be updated while workers run and influence future allocation. A rating does not remove material already stored or imported.

## Storage

The default archive is `fibu-cortex/`. Set `FIBU_CORTEX_DIR` to change it. The archive contains `blobs/`, `index.tsv`, `cursor.tsv`, optional `ratings.tsv` and a live `workers.tsv` snapshot. Storage grows over time, so monitor free disk space. Text uses the normal `FIBU_DATA` path. Run one Cortex writer per archive and avoid other data-cloud writers while Cortex is ingesting. The operating system releases the writer lock when the process exits.

Kaggle sessions run only while the notebook host is active. Save the archive and data cloud as notebook outputs if you want to resume later.
