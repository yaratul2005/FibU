# Neural Logic Runtime

The neural runtime connects FibU's existing retrieval, decision, error and quantum simulation code through one small recurrent activity matrix. It is an inspectable classical computation, not a biological brain or quantum processor.

## What updates

- **Brain pattern and matrix** keep eight bounded activation values and render each node as 0 or 1.
- **Neural context** routes incoming prompts into recall, learning, exploring, repair, reason or rest signals.
- **Memory optimization** stores only recent prompt fingerprints in a 32-entry deduplicated window. Existing BM25 indexes and explicit persistent memory remain the knowledge stores.
- **Intelligence wave** shows a bounded oscillator derived from the reason and memory activations. It is a useful runtime signal, not evidence of consciousness.
- **Quantum units** run the existing two-qubit Bell-state simulator and report its entropy. The implementation uses classical state-vector math.
- **FODM** scores the same rule, memory, data and bootstrap candidates as the current decision engine. It explains the recommended route and does not execute extra tools.
- **Possibility estimate** reports one minus decision confidence. Lower confidence makes the error-awareness neuron more active.
- **Self-fixer and error awareness** clamp invalid activations, reset invalid wave values, bound the fingerprint window, recover a malformed neural-state file, and add repairs and failures to FibU's existing error log.

Normal fibu ask, terminal chat, Windows owner conversation and the Kaggle bridge advance the matrix as prompts arrive. Run fibu neuro run for a one-second persistent heartbeat. Set FIBU_NEURO to change the default state file fibu-neuro.tsv.

## Commands

    fibu neuro status
    fibu neuro think why is the sky blue
    fibu neuro run --ticks 10 --interval-ms 1000
    fibu neuro run
    fibu neuro reset

The decision engine and state file remain inspectable. The fixer repairs the neural frame it owns. It does not silently change rules, delete knowledge or rewrite other FibU modules.
