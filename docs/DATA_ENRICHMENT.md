# Data Enrichment — how to feed FibU data it accepts

FibU grows from contributor data. You do not need permission and you do
not write code: you submit data in the formats below, and **FibU itself
accepts or denies every item through its validation engine**
(`src/validate.rs`). A denial always names the rule that failed, so you
can fix the line and resubmit. This guide and the code define the same
rules — if they ever disagree, the code wins and the guide is a bug.

## The enrichment method (how your data becomes intelligence)

```
1. Submit    one command, or a bulk file in the format below
2. Validate  the engine checks R1–R6 → ACCEPTED, or DENIED with reasons
3. Store     accepted DATA becomes a searchable data-cloud chunk,
             RULE becomes a weighted self-learning rule,
             PLANET joins a galaxy solar system under its first keyword
4. Serve     the decision engine scores rule / data / memory / bootstrap
             per question and answers from the best source
             (watch it think: `fibu decide <your question>`)
5. Reinforce every rule hit raises its weight (+0.05); asking the same
             question 3 times auto-teaches a rule from the last answer
6. Densify   planets cluster around their star; a system turns DENSE
             at 8+ planets, visible in `fibu galaxy visual`
```

Good enrichment is therefore: many small, true, atomic items, each on
its own line, from an honestly named source.

## Format 1 — single items (interactive)

```bash
fibu data add the capital of France is Paris
fibu teach ping => pong
fibu galaxy add stars shine over the ocean
fibu validate "your text here"     # ask the engine before you commit
```

## Format 2 — bulk contribution file (recommended for datasets)

One item per line, UTF-8 text. Blank lines and `#` comments are ignored.

```
DATA|<source>|<text>
RULE|<trigger>|<response>
PLANET|<text>
```

| Field | Meaning |
|---|---|
| `DATA` | a fact for the data cloud; `<source>` names where it came from (e.g. `wiki`, `manual`, your username) |
| `RULE` | when FibU hears `<trigger>`, answer `<response>` |
| `PLANET` | a galaxy data point; its first 3+ letter word becomes the star it orbits |

Import and watch the verdicts:

```bash
fibu import my-data.txt
# line 4: DENIED (R2: too short (2 chars, minimum 3))
# import complete: 12 accepted, 1 denied
```

## Validation rules — what gets accepted or denied

| Rule | Requirement |
|---|---|
| R1 | Not empty |
| R2 | Length 3–2000 characters |
| R3 | Contains at least one meaningful word (3+ letters/digits) |
| R4 | No control characters (plain spaces are fine) |
| R5 | No spam runs (same character repeated 21+ times) |
| R6 | Rules only: trigger and response must differ |

Identical DATA from the same source is de-duplicated automatically.
The `|` character is safe inside text — FibU escapes it in storage.

### Worked examples

```
DATA|manual|water is made of hydrogen and oxygen     → ACCEPTED
DATA|manual|hi                                       → DENIED (R2: too short)
RULE|capital of France|Paris                         → ACCEPTED
RULE|ping|ping                                       → DENIED (R6: trigger and response must differ)
PLANET|aaaaaaaaaaaaaaaaaaaaaaaaaaaa galaxy           → DENIED (R5: spam run)
```

## Quality guidelines (beyond the hard rules)

1. **One idea per line.** "Paris is the capital of France" teaches more
   than a paragraph containing ten facts.
2. **Name your source honestly.** `DATA|ratul|...` beats `DATA|wiki|...`
   for something you wrote yourself; decisions cite the source.
3. **Prefer questions users will ask.** Data is found by word overlap,
   so include the words a question would use ("capital", "France").
4. **Rules are behaviour, data is knowledge.** Teach a RULE for exact
   trigger→answer behaviour; add DATA for facts FibU should find and quote.
5. **Check before you share.** Run `fibu validate` while drafting, and
   `fibu import` locally before opening a data PR.

## Sharing your dataset

Add your `.txt` contribution file under `data/` in a PR (create the
folder if needed), with the local `fibu import` summary pasted into the
PR description. Maintainers re-run the import; the engine's verdicts are
the review.
