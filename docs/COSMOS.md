# Knowledge Cosmos

The cosmos is a persistent, model-independent view of the data cloud. FibU displays its identity and creator, topic galaxies, individual text particles and a black hole for review. It uses the optional system `curl` executable for internet intake.

## Start

```sh
cargo build --release
./target/release/fibu cosmos explore --cycles 1
./target/release/fibu cosmos serve
```

Open [http://127.0.0.1:8765](http://127.0.0.1:8765) on the computer running FibU. The view refreshes every ten seconds. Use `--port 9000` to change the port. On Windows the executable is `target/release/fibu.exe`.

For a continuous loop, run

```sh
./target/release/fibu cosmos explore --cycles 0 --interval-ms 60000
```

The process runs while its host remains available. Discovery rotates through English and Bengali Wikipedia searches across history, science, language and other topics. It requests at most one discovery per minute, persists the cursor, and attributes text to the article revision. Wikipedia text is available under the terms shown on the linked revision, including CC BY-SA where applicable. Searches advance through the first 100 results per topic before wrapping. Network failures are reported and retried on a later cycle. Registered HTTPS sources are also processed each cycle. Use `--registered-only` to skip Wikipedia discovery. `cosmos seed` optionally registers three public-domain text sources for the existing harness.

## View in a notebook

In Kaggle, build the repository and run exploration. Export a standalone snapshot.

```sh
./target/release/fibu cosmos explore --cycles 1
./target/release/fibu cosmos export cosmos.html
```

Then display the snapshot in a Python cell.

```python
from IPython.display import HTML, display
from html import escape
from pathlib import Path
page = escape(Path("cosmos.html").read_text(encoding="utf-8"), quote=True)
display(HTML('<iframe sandbox="allow-scripts" style="width:100%;height:850px;border:0" srcdoc="' + page + '"></iframe>'))
```

Export again after learning to update the snapshot. Notebook environments may restrict scripts or internet access.

## Formation and review

`cosmos sync` indexes existing data without fetching. A chunk becomes a particle. A topic is selected using a small keyword dictionary and a particle joins a matching galaxy using the existing DNA/RNA overlap score. A new galaxy forms when no matching galaxy is found. Radius and visual density grow with the active particle count, with rendering limits to keep the view responsive.

Each formation has ten galaxy positions. When an eleventh distinct galaxy would form, position 11 records a black-hole event, pending particles move into quarantine, and a new formation begins. The original data cloud remains intact. A black hole can have zero pending particles.

Validation, normalized duplicates, high vocabulary overlap, binary-like strings and a narrow English `not` comparison can flag material. This is a preliminary review mechanism. It cannot establish factual truth, relevance or intent. Compare sources and evidence before making decisions. The existing data cloud can reject near duplicates before they reach the cosmos.

```sh
./target/release/fibu cosmos flag 12 "Conflicts with a cited source"
./target/release/fibu cosmos restore 12
```

Flagged particles immediately leave the active view and appear in the review queue. The next black-hole event quarantines pending particles. Restore returns a reviewed particle to its original galaxy, or creates a galaxy for material that was never assigned one. Nothing is permanently deleted by the cosmos. Other FibU retrieval commands still read the original data cloud.

The default state file is `fibu-cosmos.txt`. Set `FIBU_COSMOS` to change its path and `FIBU_CREATOR` to change the displayed creator. Keep the cosmos state paired with its original `FIBU_DATA` store. Back up both files together. A lock file serializes cosmos state updates. If a process is terminated abruptly, inspect the lock file and confirm no FibU process is using it before removing a stale lock.
